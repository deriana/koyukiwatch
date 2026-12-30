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

    // Seeded sources exist and IDLIX (`src_film_01`) is enabled by default
    let sources = engine.list_sources().expect("list_sources");
    assert!(sources
        .iter()
        .any(|s| s.source_id == "src_film_01" && s.is_enabled && s.base_url == "https://z4.idlixku.com"));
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

#[tokio::test]
async fn phase3_scraper_parses_html_extracts_streams_and_detects_redirect() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    let html_search = r#"
        <html><body>
            <article class="post">
                <a class="thumb" href="/watch/frieren-ep-1"><img src="/img/frieren.jpg"/></a>
                <h2 class="title">Frieren [1080p] Sub Indo</h2>
            </article>
            <article class="post">
                <a class="thumb" href="/watch/dungeon-meshi"><img data-src="https://cdn.test/dm.jpg"/></a>
                <h2 class="title">Dungeon Meshi</h2>
            </article>
        </body></html>
    "#;

    // Target server that serves search HTML and stream HTML
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let target_addr = listener.local_addr().expect("addr");
    let target_base = format!("http://{target_addr}");

    let html_search_owned = html_search.to_string();
    tokio::spawn(async move {
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("/watch/frieren-ep-1") {
                    r#"<html><body>
                        <video><source src="https://cdn.example.com/frieren_1080p.mp4" label="1080p"/></video>
                        <track src="/subs/frieren.vtt" srclang="id"/>
                    </body></html>"#
                        .to_string()
                } else {
                    html_search_owned.clone()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });

    // Redirect server (302) pointing to target_base
    let redir_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind redir");
    let redir_addr = redir_listener.local_addr().expect("redir addr");
    let redir_base = format!("http://{redir_addr}");
    let target_base_clone = target_base.clone();
    tokio::spawn(async move {
        if let Ok((mut stream, _)) = redir_listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf).await;
            let resp = format!(
                "HTTP/1.1 302 Found\r\nLocation: {target_base_clone}/?s=frieren\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(resp.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });

    // Configure example_ref-style source via remote config pointing to redir_base
    let cfg_json = format!(
        r#"{{
            "config_version": 5,
            "sources": {{
                "src_film_01": {{
                    "base_url": "{redir_base}",
                    "search_path_template": "/?s={{query}}",
                    "item_selector": "article.post",
                    "title_selector": "h2.title",
                    "link_selector": "a.thumb",
                    "poster_selector": "img",
                    "is_enabled": true
                }}
            }}
        }}"#
    );
    let cfg_url = spawn_mock_http_server("HTTP/1.1 200 OK", "application/json", &cfg_json).await;
    engine
        .sync_remote_config(format!("{cfg_url}/cfg.json"))
        .await
        .expect("sync");

    let items = engine
        .search_media("src_film_01".into(), "frieren".into(), 1)
        .await
        .expect("search_media");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].raw_title, "Frieren [1080p] Sub Indo");
    assert_eq!(items[0].page_url, format!("{target_base}/watch/frieren-ep-1"));
    assert_eq!(
        items[0].thumbnail_url.as_deref(),
        Some(format!("{target_base}/img/frieren.jpg").as_str())
    );

    // Verify Layer 3 auto-save redirect updated base_url to target_base
    let src_after = engine
        .list_sources()
        .expect("list")
        .into_iter()
        .find(|s| s.source_id == "src_film_01")
        .expect("src_film_01");
    assert_eq!(src_after.base_url, target_base);

    // Verify get_stream_sources extracts mp4, Referer header, and .vtt subtitle
    let streams = engine
        .get_stream_sources("src_film_01".into(), items[0].page_url.clone())
        .await
        .expect("get_stream_sources");
    assert_eq!(streams.len(), 1);
    assert_eq!(
        streams[0].stream_url,
        "https://cdn.example.com/frieren_1080p.mp4"
    );
    assert_eq!(streams[0].quality, "1080p");
    assert!(!streams[0].is_hls);
    assert_eq!(
        streams[0].headers.get("Referer").map(String::as_str),
        Some(items[0].page_url.as_str())
    );
    assert_eq!(streams[0].subtitles.len(), 1);
    assert_eq!(streams[0].subtitles[0].format, "vtt");
}

#[tokio::test]
async fn phase4_title_sanitizer_cache_hit_and_api_fallback() {
    use core_rust::db::now_unix_secs;
    use core_rust::metadata::anime::fetch_anime_metadata_with_urls;
    use core_rust::metadata::tmdb::fetch_tmdb_metadata_with_base;
    use core_rust::metadata::{sanitize_title, save_cache_row};
    use core_rust::models::MetadataDetail;

    assert_eq!(sanitize_title("Frieren [1080p] Sub Indo (2023)"), "Frieren");
    assert_eq!(
        sanitize_title("Attack on Titan Episode 12 BluRay WEB-DL 720p"),
        "Attack on Titan"
    );

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Pre-populate metadata_cache with 7-day TTL; no tmdb_api_key is set, proving cache hit avoids HTTP
    let detail = MetadataDetail {
        cache_key: "movie:frieren".to_string(),
        provider: "tmdb".to_string(),
        external_id: Some("tt1234567".to_string()),
        clean_title: "Frieren".to_string(),
        overview: Some("Cached overview".to_string()),
        poster_url: None,
        backdrop_url: Some("https://image.tmdb.org/t/p/w1280/bg.jpg".to_string()),
        rating: Some(9.1),
        release_year: Some(2023),
        genres: vec!["Fantasy".to_string()],
        studios: vec!["Madhouse".to_string()],
        trailer_youtube_id: Some("yt123".to_string()),
        credits: vec![],
    };
    let raw_detail = serde_json::to_string(&detail).expect("serialize detail");
    save_cache_row(
        engine.database(),
        &detail,
        &raw_detail,
        now_unix_secs() + 86_400,
    )
    .expect("save cache");

    let fetched = engine
        .fetch_metadata("Frieren [1080p] Sub Indo (2023)".into(), "movie".into())
        .await
        .expect("cache hit should succeed without API key or network");
    assert_eq!(fetched.external_id.as_deref(), Some("tt1234567"));
    assert_eq!(fetched.overview.as_deref(), Some("Cached overview"));
    assert_eq!(
        fetched.backdrop_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w1280/bg.jpg")
    );
    assert_eq!(fetched.trailer_youtube_id.as_deref(), Some("yt123"));

    // Test Jikan 429 -> AniList GraphQL fallback
    let jikan_429 = spawn_mock_http_server("HTTP/1.1 429 Too Many Requests", "application/json", "{}").await;
    let anilist_ok = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "application/json",
        r#"{"data":{"Media":{"id":154587,"title":{"romaji":"Sousou no Frieren","english":"Frieren: Beyond Journey's End"},"description":"Mage story","averageScore":91,"seasonYear":2023,"coverImage":{"large":"https://cdn.anilist.co/frieren.jpg"}}}}"#,
    )
    .await;

    let client = core_rust::build_http_client().expect("client");
    let (anime_meta, _) = fetch_anime_metadata_with_urls(
        &client,
        &jikan_429,
        &anilist_ok,
        "Frieren",
        "anime:frieren",
    )
    .await
    .expect("AniList fallback should succeed on Jikan 429");
    assert_eq!(anime_meta.provider, "anilist");
    assert_eq!(anime_meta.external_id.as_deref(), Some("154587"));
    assert_eq!(anime_meta.rating, Some(9.1));

    // Test TMDB mock search + external_ids
    let tmdb_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind tmdb");
    let tmdb_addr = tmdb_listener.local_addr().expect("addr");
    let tmdb_base = format!("http://{tmdb_addr}");
    tokio::spawn(async move {
        for _ in 0..2 {
            if let Ok((mut stream, _)) = tmdb_listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("append_to_response") {
                    r#"{"external_ids":{"imdb_id":"tt9999999"},"genres":[{"name":"Sci-Fi"}],"credits":{"crew":[{"name":"Christopher Nolan","job":"Director"}],"cast":[{"name":"Leonardo DiCaprio","character":"Cobb","profile_path":"/leo.jpg"}]},"videos":{"results":[{"site":"YouTube","type":"Trailer","key":"YoHD9XEInc0"}]}}"#
                } else if req.contains("external_ids") {
                    r#"{"imdb_id":"tt9999999"}"#
                } else {
                    r#"{"results":[{"id":42,"title":"Inception","overview":"Dreams","poster_path":"/p.jpg","backdrop_path":"/b.jpg","vote_average":8.8,"release_date":"2010-07-16"}]}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });

    let (tmdb_meta, _) =
        fetch_tmdb_metadata_with_base(&client, &tmdb_base, "key", "Inception", "movie", "movie:inception")
            .await
            .expect("tmdb mock");
    assert_eq!(tmdb_meta.external_id.as_deref(), Some("tt9999999"));
    assert_eq!(tmdb_meta.release_year, Some(2010));
}

#[tokio::test]
async fn phase5_download_local_first_playback_subtitles_and_clean_delete() {
    use std::collections::HashMap;
    use std::path::Path;
    use std::time::Duration;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // 1. Mock video file server & managed subtitle server
    let video_payload = "MOCK_MP4_VIDEO_BYTES_1234567890";
    let video_url =
        spawn_mock_http_server("HTTP/1.1 200 OK", "video/mp4", video_payload).await;
    let sub_url = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "text/vtt",
        "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nHello",
    )
    .await;

    // 2. Attach user-provided local subtitle (is_managed_file = 0) and reject invalid ext
    let local_sub = dir.path().join("external_user.srt");
    std::fs::write(&local_sub, "1\n00:00:00,000 --> 00:00:01,000\nHi\n").expect("write srt");
    assert!(engine
        .attach_local_subtitle("m1".into(), "ep1".into(), "en".into(), "bad.txt".into())
        .is_err());
    engine
        .attach_local_subtitle(
            "m1".into(),
            "ep1".into(),
            "en".into(),
            local_sub.to_string_lossy().to_string(),
        )
        .expect("attach_local_subtitle");

    // 3. Download managed subtitle (is_managed_file = 1)
    engine
        .download_subtitle(
            "m1".into(),
            "ep1".into(),
            "id".into(),
            format!("{sub_url}/sub.vtt"),
        )
        .await
        .expect("download_subtitle");

    // 4. Save watch progress
    engine
        .save_watch_progress("m1".into(), "ep1".into(), 45_000, 120_000)
        .expect("save_watch_progress");

    // 5. Start chunked download and wait for completion
    let download_id = engine
        .start_download(
            "m1".into(),
            "ep1".into(),
            format!("{video_url}/video.mp4"),
            HashMap::new(),
        )
        .await
        .expect("start_download");

    let mut completed_job = None;
    for _ in 0..40 {
        let job = engine
            .get_download_status(download_id.clone())
            .expect("get_download_status");
        if job.status == "completed" {
            completed_job = Some(job);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let job = completed_job.expect("download should complete");
    assert_eq!(job.downloaded_bytes, video_payload.len() as i64);
    assert!(Path::new(&job.local_path).exists());

    // 6. Local-First Playback Resolver returns is_local = true + resume_position_ms + 2 subtitles
    let target = engine
        .resolve_playback(
            "m1".into(),
            "ep1".into(),
            "https://online.example.com/fallback.mp4".into(),
        )
        .expect("resolve_playback");
    assert!(target.is_local);
    assert!(target.uri.starts_with("file://"));
    assert_eq!(target.resume_position_ms, 45_000);
    assert_eq!(target.subtitles.len(), 2);

    // 7. Clean delete removes video file, managed subtitle, and DB rows (keeps user local_sub)
    let managed_sub_path = target
        .subtitles
        .iter()
        .find(|s| s.language == "id")
        .expect("managed sub")
        .local_path
        .clone();
    engine
        .delete_download(download_id.clone())
        .await
        .expect("delete_download");

    assert!(!Path::new(&job.local_path).exists());
    assert!(!Path::new(&managed_sub_path).exists());
    assert!(local_sub.exists(), "user-attached subtitle must not be deleted");
    assert!(engine.get_download_status(download_id).is_err());

    // 8. After delete, resolve_playback falls back to online stream
    let fallback = engine
        .resolve_playback(
            "m1".into(),
            "ep1".into(),
            "https://online.example.com/fallback.mp4".into(),
        )
        .expect("fallback");
    assert!(!fallback.is_local);
    assert_eq!(fallback.uri, "https://online.example.com/fallback.mp4");
}

#[test]
fn stage2_site_parsers_otakudesu_kusonime_and_idlix() {
    use core_rust::scraper::{idlix, kusonime, otakudesu};

    // 1. Otakudesu: home, schedule, genre, detail, episode streams
    let otaku_home = r#"
        <div class="venz"><ul>
            <li><div class="detpost"><div class="epz">Episode 7</div><div class="epztipe">Minggu</div><div class="newnime">28 Des</div>
                <div class="thumb"><a href="/anime/spirit-circle/"><div class="thumbz"><img src="/img/sc.jpg"/><h2 class="jdlflm">Spirit Circle</h2></div></a></div>
            </div></li>
        </ul></div>
        <div class="venz"><ul>
            <li><div class="detpost"><div class="epz">12 Episode</div><div class="epztipe">8.5</div><div class="newnime">20 Des</div>
                <div class="thumb"><a href="/anime/frieren/"><div class="thumbz"><img src="/img/fr.jpg"/><h2 class="jdlflm">Frieren</h2></div></a></div>
            </div></li>
        </ul></div>
    "#;
    let (ongoing, complete) =
        otakudesu::parse_home_sections(otaku_home, "https://otakudesu.host", "src_anime_01");
    assert_eq!(ongoing.len(), 1);
    assert_eq!(ongoing[0].raw_title, "Spirit Circle");
    assert_eq!(ongoing[0].badge.as_deref(), Some("Episode 7"));
    assert_eq!(complete.len(), 1);
    assert_eq!(complete[0].raw_title, "Frieren");

    let otaku_sched = r#"
        <div class="kglist321"><h2>Senin</h2><ul><li><a href="https://otakudesu.host/anime/majo/">Majo</a></li></ul></div>
        <div class="kglist321"><h2>Selasa</h2><ul><li><a href="https://otakudesu.host/anime/chii/">Chii</a></li></ul></div>
    "#;
    let sched = otakudesu::parse_schedule(otaku_sched, "https://otakudesu.host", "src_anime_01");
    assert_eq!(sched.len(), 2);
    assert_eq!(sched[0].day, "Senin");
    assert_eq!(sched[0].items[0].title, "Majo");

    let otaku_ep = r##"
        <h1 class="posttl">Frieren Episode 10</h1>
        <div id="embed_holder"><iframe src="https://desustream.net/embed/123"></iframe></div>
        <div class="mirrorstream">
            <ul class="m720p"><li><a href="#" data-content="eyJpZCI6MSwiaSI6MCwicSI6IjcyMHAifQ==" data-default="true">updesu</a></li></ul>
        </div>
        <div class="download"><ul><li><strong>Mp4 720p</strong> <a href="https://odfiles.test/1">ODFiles</a></li></ul></div>
    "##;
    let ep_info = otakudesu::parse_episode_streams(
        otaku_ep,
        "https://otakudesu.host/episode/frieren-10/",
        "UA",
    );
    assert_eq!(
        ep_info.default_embed_url.as_deref(),
        Some("https://desustream.net/embed/123")
    );
    assert_eq!(ep_info.mirrors.len(), 1);
    assert!(ep_info.mirrors[0].is_default);
    assert_eq!(ep_info.download_groups.len(), 1);

    // 2. Kusonime: cards & batch download detail
    let kuso_detail = r#"
        <h1 class="jdlz">Sousou no Frieren Season 2 BD Batch</h1>
        <div class="post-thumb"><img src="https://kusonime.com/poster.webp"/></div>
        <div class="lexot"><div class="info"><p><b>Score</b>: 8.84</p></div></div>
        <div id="dl"><div class="smokeddlrh">
            <div class="smokettlrh">Download Frieren S2 BD</div>
            <div class="smokeurlrh"><strong>1080P</strong> <a href="https://drive.test/1">Google Drive</a> | <a href="https://pixeldrain.test/1">Pixeldrain</a></div>
            <div class="smokeurlrh"><strong>Subtitle</strong> <a href="https://drive.test/sub">Google Drive</a></div>
        </div></div>
    "#;
    let k_det = kusonime::parse_detail_and_batch(
        kuso_detail,
        "https://kusonime.com/frieren-s2-batch/",
        "src_anime_02",
    );
    assert_eq!(k_det.batch_packages.len(), 1);
    assert_eq!(k_det.batch_packages[0].qualities.len(), 2);
    assert_eq!(k_det.batch_packages[0].qualities[0].quality, "1080P");
    assert_eq!(k_det.batch_packages[0].qualities[0].links.len(), 2);

    // 3. IDLIX: home rows & collections JSON-LD
    let idlix_home = r#"
        <section class="sr-only" aria-label="IDLIX content catalog">
            <div><h2>Trending Now</h2><ul><li><a href="/movie/avengers-2026">Avengers</a></li><li><a href="/series/harry-potter-2026">Harry Potter</a></li></ul></div>
        </section>
    "#;
    let rows = idlix::parse_home_rows(idlix_home, "https://z4.idlixku.com", "src_film_01");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Trending Now");
    assert_eq!(rows[0].items.len(), 2);
    assert_eq!(rows[0].items[1].category, "series");

    let idlix_col = r#"<script type="application/ld+json">{"@type":"CollectionPage","mainEntity":{"itemListElement":[{"name":"Marvel","url":"https://z4.idlixku.com/collection/marvel"}]}}</script>"#;
    let cols = idlix::parse_collections(idlix_col, "https://z4.idlixku.com");
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].name, "Marvel");

    let idlix_api_hp = serde_json::json!({
        "above": [{
            "type": "featured",
            "title": "Featured",
            "data": [{
                "contentType": "movie",
                "content": {
                    "title": "Avengers: Doomsday",
                    "slug": "avengers-doomsday-2026",
                    "posterPath": "/poster.jpg",
                    "quality": "WEB-DL",
                    "releaseDate": "2026-12-15",
                    "voteAverage": "7.8"
                }
            }]
        }],
        "below": []
    });
    let api_rows = idlix::parse_api_homepage(&idlix_api_hp, "https://z4.idlixku.com", "src_film_01");
    assert_eq!(api_rows.len(), 1);
    assert_eq!(api_rows[0].items[0].raw_title, "Avengers: Doomsday");
    assert_eq!(
        api_rows[0].items[0].thumbnail_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/poster.jpg")
    );
    let watch_info = idlix::build_watch_stream_info("Avengers", "https://z4.idlixku.com/movie/avengers-doomsday-2026");
    assert_eq!(
        watch_info.download_groups[0].links[0].url,
        "https://z4.idlixku.com/movie/avengers-doomsday-2026?play=1"
    );

    // 4. Direct host URL normalization (Pixeldrain & Google Drive) + Kusonime A-Z BD fallback
    use core_rust::scraper::extractor::normalize_direct_host_url;
    let (pd_url, pd_direct) = normalize_direct_host_url("https://pixeldrain.com/u/BsCwjhua");
    assert!(pd_direct);
    assert_eq!(pd_url, "https://pixeldrain.com/api/file/BsCwjhua");

    let (gd_url, gd_direct) = normalize_direct_host_url(
        "https://drive.usercontent.google.com/download?id=ABC123&export=download",
    );
    assert!(gd_direct);
    assert!(gd_url.contains("confirm=t"));

    let kuso_bd_az = r#"<div class="daftarkartun"><div id="abtext"><div class="penzbar"><a href="https://kusonime.com/frieren-bd/">Frieren BD</a></div></div></div>"#;
    let bd_items =
        kusonime::parse_card_list_paged(kuso_bd_az, "https://kusonime.com", "src_anime_02", 1);
    assert_eq!(bd_items.len(), 1);
    assert_eq!(bd_items[0].raw_title, "Frieren BD");

    // 5. LK21: cards, detail, and watch server tabs
    use core_rust::scraper::lk21;
    let lk_html = r#"
        <article class="item-infinite">
            <div class="content-thumbnail"><img src="/poster.jpg"/></div>
            <div class="gmr-rating-item">7.5</div>
            <div class="gmr-quality-item">HD</div>
            <h2 class="entry-title"><a href="/o-m-operation-mole-2026/">O.M: Operation Mole (2026)</a></h2>
        </article>
    "#;
    let lk_cards = lk21::parse_article_cards(lk_html, "https://tv2.layarkaca21.dad", "src_film_02");
    assert_eq!(lk_cards.len(), 1);
    assert_eq!(lk_cards[0].raw_title, "O.M: Operation Mole (2026)");
    assert_eq!(lk_cards[0].badge.as_deref(), Some("HD"));

    let lk_watch = r#"
        <h1 class="entry-title">O.M: Operation Mole (2026)</h1>
        <div class="gmr-embed-responsive"><iframe src="https://byseqekaho.com/e/abc"></iframe></div>
        <ul class="muvipro-player-tabs">
            <li><a href="/o-m-operation-mole-2026/" class="active">Server 1</a></li>
            <li><a href="/o-m-operation-mole-2026/?player=2">Server 2</a></li>
        </ul>
    "#;
    let lk_streams = lk21::parse_watch_streams(
        lk_watch,
        "https://tv2.layarkaca21.dad/o-m-operation-mole-2026/",
        "UA",
    );
    assert_eq!(
        lk_streams.default_embed_url.as_deref(),
        Some("https://byseqekaho.com/e/abc")
    );
    assert_eq!(lk_streams.mirrors.len(), 2);
    assert_eq!(
        lk_streams.mirrors[1].data_content,
        "https://tv2.layarkaca21.dad/o-m-operation-mole-2026/?player=2"
    );
}

#[tokio::test]
async fn stage3_ping_source_and_edit_source_updates_url_and_enabled() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    let ok_server = spawn_mock_http_server("HTTP/1.1 200 OK", "text/html", "<html>OK</html>").await;

    // Update src_film_02 URL + toggle enabled
    let updated = engine
        .update_source(
            "src_film_02".into(),
            Some(ok_server.clone()),
            Some("/?s={query}".into()),
            Some(true),
        )
        .expect("update_source");
    assert_eq!(updated.base_url, ok_server);
    assert!(updated.is_enabled);

    // Ping single source -> reachable=true, status=200
    let ping = engine
        .ping_source("src_film_02".into())
        .await
        .expect("ping_source");
    assert!(ping.reachable);
    assert_eq!(ping.http_status, Some(200));
    assert!(!ping.redirected);
    assert!(ping.error.is_none());

    // Disable source via update_source
    let disabled = engine
        .update_source("src_film_02".into(), None, None, Some(false))
        .expect("disable");
    assert!(!disabled.is_enabled);
}

#[tokio::test]
async fn stage4_free_movie_metadata_and_music_lyrics_artist_mocks() {
    use core_rust::metadata::free_movie::{fetch_imdb_suggestion, fetch_tvmaze};
    use core_rust::music::artist::get_artist_info_with_bases;
    use core_rust::music::lyrics::get_lyrics_with_urls;

    let client = core_rust::build_http_client().expect("client");

    // 1. Free TVMaze mock (series + cast with actor photo)
    let tvmaze_srv = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "application/json",
        r#"{"id":169,"name":"Breaking Bad","summary":"<p>Chemistry teacher.</p>","genres":["Drama"],"premiered":"2008-01-20","rating":{"average":9.3},"image":{"original":"https://img.test/bb.jpg"},"network":{"name":"AMC"},"_embedded":{"cast":[{"person":{"name":"Bryan Cranston","image":{"medium":"https://img.test/bc.jpg"}},"character":{"name":"Walter White"}}]}}"#,
    )
    .await;
    let (tv_meta, _) = fetch_tvmaze(&client, &tvmaze_srv, "Breaking Bad", "series:breaking bad")
        .await
        .expect("tvmaze");
    assert_eq!(tv_meta.provider, "tvmaze");
    assert_eq!(tv_meta.overview.as_deref(), Some("Chemistry teacher."));
    assert_eq!(tv_meta.credits.len(), 1);
    assert_eq!(tv_meta.credits[0].name, "Bryan Cranston");

    // 2. Free IMDb suggestion CDN mock
    let imdb_srv = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "application/json",
        r#"{"d":[{"id":"tt1375666","l":"Inception","y":2010,"s":"Leonardo DiCaprio, Tom Hardy","i":{"imageUrl":"https://m.media-amazon.com/inc.jpg"}}]}"#,
    )
    .await;
    let (mv_meta, _) = fetch_imdb_suggestion(&client, &imdb_srv, "Inception", "movie:inception")
        .await
        .expect("imdb");
    assert_eq!(mv_meta.provider, "imdb_public");
    assert_eq!(mv_meta.external_id.as_deref(), Some("tt1375666"));
    assert_eq!(mv_meta.credits.len(), 2);

    // 3. LRCLIB synced lyrics mock + LRC parser
    use core_rust::music::lyrics::parse_lrc;
    let parsed_lines = parse_lrc("[ti:Idol]\n[00:10.50][01:02.125] Chorus line\n[00:01.20] Intro");
    assert_eq!(parsed_lines.len(), 3);
    assert_eq!(parsed_lines[0].time_ms, 1200);
    assert_eq!(parsed_lines[0].text, "Intro");
    assert_eq!(parsed_lines[1].time_ms, 10500);
    assert_eq!(parsed_lines[2].time_ms, 62125);

    let lrc_srv = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "application/json",
        r#"{"trackName":"Idol","artistName":"YOASOBI","albumName":"The Book 3","duration":213.0,"instrumental":false,"plainLyrics":"Muteki no egao","syncedLyrics":"[00:01.00] Muteki no egao\n[00:04.25] Shiritai"}"#,
    )
    .await;
    let lyr = get_lyrics_with_urls(&client, &lrc_srv, &lrc_srv, "Idol", Some("YOASOBI"), Some(213))
        .await
        .expect("lyrics");
    assert_eq!(lyr.track_name, "Idol");
    assert!(lyr.synced_lyrics.is_some());
    assert_eq!(lyr.synced_lines.len(), 2);
    assert_eq!(lyr.synced_lines[0].time_ms, 1000);
    assert_eq!(lyr.synced_lines[1].time_ms, 4250);

    // 4. Deezer artist + Wikipedia bio mock
    let dz_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind dz");
    let dz_addr = dz_listener.local_addr().expect("addr");
    let dz_base = format!("http://{dz_addr}");
    tokio::spawn(async move {
        for _ in 0..3 {
            if let Ok((mut stream, _)) = dz_listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("/search/artist") {
                    r#"{"data":[{"id":108,"name":"YOASOBI","picture_xl":"https://dz.test/y.jpg","nb_fan":130000,"nb_album":67}]}"#
                } else if req.contains("/top") {
                    r#"{"data":[{"id":1,"title":"Idol","duration":213,"preview":"https://dz.test/p.mp3","album":{"title":"The Book 3","cover_big":"https://dz.test/c.jpg"}}]}"#
                } else {
                    r#"{"data":[{"id":9,"title":"The Book 3","cover_big":"https://dz.test/c.jpg","release_date":"2023-10-04","record_type":"album"}]}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });
    let wiki_srv = spawn_mock_http_server(
        "HTTP/1.1 200 OK",
        "application/json",
        r#"{"extract":"Yoasobi is a Japanese music duo."}"#,
    )
    .await;
    let artist = get_artist_info_with_bases(&client, &dz_base, &wiki_srv, "YOASOBI")
        .await
        .expect("artist");
    assert_eq!(artist.name, "YOASOBI");
    assert_eq!(artist.top_tracks.len(), 1);
    assert_eq!(artist.albums.len(), 1);
    assert_eq!(
        artist.bio.as_deref(),
        Some("Yoasobi is a Japanese music duo.")
    );
}

#[test]
fn feature1_unified_collections_across_music_film_and_anime() {
    use core_rust::models::AddCollectionItemInput;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Create a mixed collection (Anime + Music + Movie in one unified playlist)
    let col = engine
        .create_collection(
            "Weekend Mix".into(),
            Some("Anime + Film + OST".into()),
            Some("mixed".into()),
            None,
        )
        .expect("create_collection");

    engine
        .add_collection_item(
            col.collection_id.clone(),
            AddCollectionItemInput {
                media_id: "anime_1".into(),
                media_type: "anime".into(),
                source_id: "src_anime_01".into(),
                title: "Frieren".into(),
                subtitle: Some("Ep 10".into()),
                thumbnail_url: Some("https://img.test/frieren.jpg".into()),
                page_url: "https://otakudesu.host/anime/frieren/".into(),
                stream_hint: None,
            },
        )
        .expect("add anime");

    engine
        .add_collection_item(
            col.collection_id.clone(),
            AddCollectionItemInput {
                media_id: "song_1".into(),
                media_type: "music".into(),
                source_id: "soundcloud".into(),
                title: "Idol".into(),
                subtitle: Some("YOASOBI".into()),
                thumbnail_url: Some("https://img.test/idol.jpg".into()),
                page_url: "https://soundcloud.com/idol".into(),
                stream_hint: Some("https://api-v2.soundcloud.com/media/1".into()),
            },
        )
        .expect("add music");

    engine
        .add_collection_item(
            col.collection_id.clone(),
            AddCollectionItemInput {
                media_id: "movie_1".into(),
                media_type: "movie".into(),
                source_id: "src_film_02".into(),
                title: "Inception".into(),
                subtitle: Some("2010".into()),
                thumbnail_url: None,
                page_url: "https://tv2.layarkaca21.dad/inception/".into(),
                stream_hint: None,
            },
        )
        .expect("add movie");

    // Auto-cover picks first item's thumbnail + item_count == 3
    let list = engine.list_collections(None).expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].item_count, 3);
    assert_eq!(
        list[0].cover_url.as_deref(),
        Some("https://img.test/frieren.jpg")
    );

    // Filter items by media_type == "music"
    let music_only = engine
        .list_collection_items(col.collection_id.clone(), Some("music".into()))
        .expect("music items");
    assert_eq!(music_only.len(), 1);
    assert_eq!(music_only[0].title, "Idol");

    // Reorder items: movie_1, song_1, anime_1
    engine
        .reorder_collection_items(
            col.collection_id.clone(),
            vec!["movie_1".into(), "song_1".into(), "anime_1".into()],
        )
        .expect("reorder");
    let reordered = engine
        .list_collection_items(col.collection_id.clone(), None)
        .expect("list reordered");
    assert_eq!(reordered[0].media_id, "movie_1");
    assert_eq!(reordered[1].media_id, "song_1");
    assert_eq!(reordered[2].media_id, "anime_1");

    // Remove item & delete collection (cascade)
    engine
        .remove_collection_item(col.collection_id.clone(), "song_1".into())
        .expect("remove");
    assert_eq!(
        engine
            .list_collection_items(col.collection_id.clone(), None)
            .expect("after remove")
            .len(),
        2
    );
    engine
        .delete_collection(col.collection_id.clone())
        .expect("delete");
    assert!(engine.list_collections(None).expect("empty").is_empty());
}

#[test]
fn feature2_unified_library_and_favorites() {
    use core_rust::models::UpsertLibraryItemInput;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Rating validation (out of 1..=10 rejected)
    assert!(engine
        .upsert_library_item(UpsertLibraryItemInput {
            media_id: "bad".into(),
            media_type: "movie".into(),
            source_id: "src_film_02".into(),
            title: "Bad Rating".into(),
            subtitle: None,
            thumbnail_url: None,
            page_url: "https://lk21.test/bad".into(),
            status: Some("completed".into()),
            is_favorite: None,
            user_rating: Some(11.0),
            notes: None,
        })
        .is_err());

    // Save anime (active, fav) and music (completed, non-fav)
    engine
        .upsert_library_item(UpsertLibraryItemInput {
            media_id: "a1".into(),
            media_type: "anime".into(),
            source_id: "src_anime_01".into(),
            title: "Frieren".into(),
            subtitle: Some("Season 2".into()),
            thumbnail_url: None,
            page_url: "https://otaku.test/frieren".into(),
            status: Some("active".into()),
            is_favorite: Some(true),
            user_rating: Some(9.5),
            notes: Some("Masterpiece".into()),
        })
        .expect("upsert anime");

    engine
        .upsert_library_item(UpsertLibraryItemInput {
            media_id: "s1".into(),
            media_type: "music".into(),
            source_id: "soundcloud".into(),
            title: "Idol".into(),
            subtitle: Some("YOASOBI".into()),
            thumbnail_url: None,
            page_url: "https://sc.test/idol".into(),
            status: Some("completed".into()),
            is_favorite: Some(false),
            user_rating: None,
            notes: None,
        })
        .expect("upsert music");

    assert_eq!(engine.list_library(None, None, false).expect("all").len(), 2);
    assert_eq!(engine.list_library(None, None, true).expect("favs").len(), 1);
    assert_eq!(
        engine
            .list_library(Some("music".into()), None, false)
            .expect("music")
            .len(),
        1
    );

    // Toggle favorite on music track
    let fav_music = engine.toggle_favorite("s1".into(), true).expect("toggle");
    assert!(fav_music.is_favorite);
    assert_eq!(engine.list_library(None, None, true).expect("2 favs").len(), 2);

    // Remove item
    engine.remove_library_item("a1".into()).expect("remove");
    assert_eq!(engine.list_library(None, None, false).expect("1 left").len(), 1);
}

#[test]
fn feature3_upgraded_unified_playback_history_and_most_played() {
    use core_rust::models::SaveWatchHistoryInput;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Save anime ep (95% -> auto is_completed = true)
    engine
        .save_watch_history(SaveWatchHistoryInput {
            media_id: "a1".into(),
            episode_id: "ep10".into(),
            position_ms: 95_000,
            duration_ms: 100_000,
            media_type: Some("anime".into()),
            source_id: Some("src_anime_01".into()),
            title: Some("Frieren".into()),
            thumbnail_url: Some("https://img.test/fr.jpg".into()),
            page_url: Some("https://otaku.test/fr".into()),
        })
        .expect("save anime");

    // Play same music track 3 times -> play_count == 3
    for _ in 0..3 {
        engine
            .save_watch_history(SaveWatchHistoryInput {
                media_id: "s1".into(),
                episode_id: "track".into(),
                position_ms: 50_000,
                duration_ms: 213_000,
                media_type: Some("music".into()),
                source_id: Some("soundcloud".into()),
                title: Some("Idol".into()),
                thumbnail_url: None,
                page_url: Some("https://sc.test/idol".into()),
            })
            .expect("save music");
    }

    let anime_hist = engine
        .list_watch_history_filtered(Some("anime".into()), None, 10)
        .expect("anime hist");
    assert_eq!(anime_hist.len(), 1);
    assert!(anime_hist[0].is_completed);
    assert_eq!(anime_hist[0].title, "Frieren");

    let most_played = engine
        .list_watch_history_filtered(None, Some("most_played".into()), 10)
        .expect("most played");
    assert_eq!(most_played[0].media_id, "s1");
    assert_eq!(most_played[0].play_count, 3);
    assert!(!most_played[0].is_completed);

    // Clear music history only -> anime history remains
    engine
        .clear_watch_history(Some("music".into()))
        .expect("clear music");
    assert_eq!(engine.list_watch_history(10).expect("remaining").len(), 1);
}

#[test]
fn feature4_unified_playback_queue_append_play_next_and_replace() {
    use core_rust::models::QueueItemInput;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    let mk = |id: &str, mt: &str, title: &str| QueueItemInput {
        media_id: id.into(),
        episode_id: None,
        media_type: mt.into(),
        source_id: "src".into(),
        title: title.into(),
        subtitle: None,
        thumbnail_url: None,
        page_url: format!("https://example.test/{id}"),
        stream_hint: None,
    };

    // Append 2 items
    let q = engine
        .enqueue_items(vec![mk("s1", "music", "Song 1"), mk("s2", "music", "Song 2")], "append".into())
        .expect("append");
    assert_eq!(q.len(), 2);
    assert_eq!(q[0].media_id, "s1");

    // Play Next inserts at front (position 0)
    let q2 = engine
        .enqueue_items(vec![mk("a1", "anime", "Ep Next")], "play_next".into())
        .expect("play_next");
    assert_eq!(q2.len(), 3);
    assert_eq!(q2[0].media_id, "a1");
    assert_eq!(q2[1].media_id, "s1");

    // Remove 1 item
    engine
        .remove_queue_item(q2[0].queue_id.clone())
        .expect("remove");
    assert_eq!(engine.list_queue().expect("list").len(), 2);

    // Replace wipes queue
    let q3 = engine
        .enqueue_items(vec![mk("m1", "movie", "Marathon Movie")], "replace".into())
        .expect("replace");
    assert_eq!(q3.len(), 1);
    assert_eq!(q3[0].media_id, "m1");

    engine.clear_queue().expect("clear");
    assert!(engine.list_queue().expect("empty").is_empty());
}

#[test]
fn feature5_unified_search_history_record_filter_and_clear() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    engine
        .record_search_history("Frieren".into(), Some("anime".into()))
        .expect("rec anime");
    engine
        .record_search_history("YOASOBI".into(), Some("music".into()))
        .expect("rec music");
    engine
        .record_search_history("Batman".into(), Some("film".into()))
        .expect("rec film");
    // Re-recording Frieren deduplicates cleanly
    engine
        .record_search_history("Frieren".into(), Some("anime".into()))
        .expect("dedup");

    assert_eq!(engine.list_search_history(None, 10).expect("all").len(), 3);
    let music_only = engine
        .list_search_history(Some("music".into()), 10)
        .expect("music");
    assert_eq!(music_only.len(), 1);
    assert_eq!(music_only[0].query, "YOASOBI");

    // Delete single entry
    engine
        .delete_search_history(Some("Batman".into()), None)
        .expect("del 1");
    assert_eq!(engine.list_search_history(None, 10).expect("2 left").len(), 2);

    // Clear all
    engine.delete_search_history(None, None).expect("clear all");
    assert!(engine
        .list_search_history(None, 10)
        .expect("empty")
        .is_empty());
}

#[tokio::test]
async fn feature6_offline_lyrics_cache_storage_summary_and_cleaner() {
    use core_rust::library::storage::save_cached_lyrics;
    use core_rust::metadata::save_cache_row;
    use core_rust::models::{LyricLine, LyricsResult, MetadataDetail};

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // 1. Seed offline lyrics cache and verify get_lyrics returns cached lines offline
    let sample_lyrics = LyricsResult {
        track_name: "Offline Song".into(),
        artist_name: "Offline Artist".into(),
        album_name: None,
        duration_secs: Some(180.0),
        instrumental: false,
        plain_lyrics: Some("Hello world".into()),
        synced_lyrics: Some("[00:02.50] Hello world".into()),
        synced_lines: vec![LyricLine {
            time_ms: 2500,
            text: "Hello world".into(),
        }],
    };
    save_cached_lyrics(
        engine.database(),
        "Offline Song",
        Some("Offline Artist"),
        &sample_lyrics,
    )
    .expect("save lyrics cache");

    let offline_res = engine
        .get_lyrics("Offline Song".into(), Some("Offline Artist".into()), None)
        .await
        .expect("offline cache hit");
    assert_eq!(offline_res.synced_lines.len(), 1);
    assert_eq!(offline_res.synced_lines[0].time_ms, 2500);

    // 2. Write a dummy download file & expired metadata row, check storage summary & clean cache
    std::fs::write(engine.data_dir().join("downloads").join("sample.mp4"), b"1234567890")
        .expect("write dummy");
    let expired = MetadataDetail {
        cache_key: "movie:expired".into(),
        provider: "tmdb".into(),
        external_id: None,
        clean_title: "Expired".into(),
        overview: None,
        poster_url: None,
        backdrop_url: None,
        rating: None,
        release_year: None,
        genres: vec![],
        studios: vec![],
        trailer_youtube_id: None,
        credits: vec![],
    };
    save_cache_row(engine.database(), &expired, "{}", 1).expect("save expired");

    let summary = engine.get_storage_summary().expect("storage summary");
    assert_eq!(summary.downloads_bytes, 10);
    assert_eq!(summary.downloads_count, 1);
    assert_eq!(summary.lyrics_cache_count, 1);
    assert_eq!(summary.metadata_cache_count, 1);
    assert!(summary.db_bytes > 0);

    let cleaned = engine.clean_expired_cache().expect("clean");
    assert_eq!(cleaned.expired_metadata_removed, 1);
    assert!(cleaned.vacuumed);
    assert_eq!(
        engine
            .get_storage_summary()
            .expect("after clean")
            .metadata_cache_count,
        0
    );
}

#[test]
fn feature7_backup_export_excludes_secrets_and_roundtrips_to_new_device() {
    use core_rust::models::{
        AddCollectionItemInput, SaveWatchHistoryInput, UpsertLibraryItemInput,
    };

    let dir_pc = tempdir().expect("pc tempdir");
    let pc = CoreEngine::new(dir_pc.path().to_string_lossy().to_string()).expect("init pc");

    // Seed data on Device 1 (PC)
    pc.set_setting("tmdb_api_key".into(), Some("SUPER_SECRET_KEY".into()))
        .expect("secret");
    let col = pc
        .create_collection("Sync Playlist".into(), None, Some("music".into()), None)
        .expect("col");
    pc.add_collection_item(
        col.collection_id.clone(),
        AddCollectionItemInput {
            media_id: "song_sync".into(),
            media_type: "music".into(),
            source_id: "soundcloud".into(),
            title: "Idol".into(),
            subtitle: Some("YOASOBI".into()),
            thumbnail_url: None,
            page_url: "https://sc.test/idol".into(),
            stream_hint: None,
        },
    )
    .expect("add item");
    pc.upsert_library_item(UpsertLibraryItemInput {
        media_id: "anime_sync".into(),
        media_type: "anime".into(),
        source_id: "src_anime_01".into(),
        title: "Frieren".into(),
        subtitle: None,
        thumbnail_url: None,
        page_url: "https://otaku.test/fr".into(),
        status: Some("active".into()),
        is_favorite: Some(true),
        user_rating: Some(9.0),
        notes: None,
    })
    .expect("lib");
    pc.save_watch_history(SaveWatchHistoryInput {
        media_id: "anime_sync".into(),
        episode_id: "ep1".into(),
        position_ms: 40_000,
        duration_ms: 100_000,
        media_type: Some("anime".into()),
        source_id: Some("src_anime_01".into()),
        title: Some("Frieren".into()),
        thumbnail_url: None,
        page_url: Some("https://otaku.test/fr".into()),
    })
    .expect("hist");

    let exported = pc.export_backup_json().expect("export");
    assert!(
        !exported.contains("SUPER_SECRET_KEY"),
        "tmdb_api_key must be excluded from backup export"
    );

    // Import into Device 2 (Android Smart TV)
    let dir_tv = tempdir().expect("tv tempdir");
    let tv = CoreEngine::new(dir_tv.path().to_string_lossy().to_string()).expect("init tv");
    let summary = tv.import_backup_json(exported, false).expect("import");
    assert_eq!(summary.collections_imported, 1);
    assert_eq!(summary.collection_items_imported, 1);
    assert_eq!(summary.library_imported, 1);
    assert_eq!(summary.history_imported, 1);

    assert_eq!(tv.list_collections(None).expect("tv cols").len(), 1);
    assert_eq!(tv.list_library(None, None, true).expect("tv favs").len(), 1);
    assert_eq!(tv.list_watch_history(10).expect("tv hist").len(), 1);
}

#[test]
fn feature8_multi_profile_isolation_and_pin_verification() {
    use core_rust::models::UpsertLibraryItemInput;

    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Default profile exists and is active
    let active = engine.get_active_profile().expect("active");
    assert_eq!(active.profile_id, "default");
    assert!(active.is_active);
    assert!(engine.delete_profile("default".into()).is_err());

    // Add item in default profile
    engine
        .upsert_library_item(UpsertLibraryItemInput {
            media_id: "shared_id".into(),
            media_type: "anime".into(),
            source_id: "src_anime_01".into(),
            title: "Default's Anime".into(),
            subtitle: None,
            thumbnail_url: None,
            page_url: "https://otaku.test/1".into(),
            status: Some("active".into()),
            is_favorite: Some(true),
            user_rating: None,
            notes: None,
        })
        .expect("default lib");

    // Create PIN-protected profile ("TV Keluarga")
    let tv_prof = engine
        .create_profile(
            "TV Keluarga".into(),
            Some("#00AAFF".into()),
            Some("1234".into()),
            true,
        )
        .expect("create profile");
    assert!(tv_prof.has_pin);
    assert!(tv_prof.is_kids);

    // Switching without PIN or wrong PIN must fail
    assert!(engine
        .switch_profile(tv_prof.profile_id.clone(), None)
        .is_err());
    assert!(engine
        .switch_profile(tv_prof.profile_id.clone(), Some("9999".into()))
        .is_err());

    // Switching with right PIN succeeds & isolates library cleanly!
    let switched = engine
        .switch_profile(tv_prof.profile_id.clone(), Some("1234".into()))
        .expect("switch ok");
    assert!(switched.is_active);
    assert!(engine.list_library(None, None, false).expect("isolated").is_empty());

    // Add item in TV Keluarga profile
    engine
        .create_collection("Kids Cartoons".into(), None, Some("anime".into()), None)
        .expect("kids col");
    assert_eq!(engine.list_collections(None).expect("kids cols").len(), 1);

    // Deleting active profile cascades its data and switches back to default
    engine
        .delete_profile(tv_prof.profile_id.clone())
        .expect("delete tv profile");
    assert_eq!(
        engine.get_active_profile().expect("back to default").profile_id,
        "default"
    );
    assert_eq!(engine.list_library(None, None, false).expect("default intact").len(), 1);
    assert!(engine.list_collections(None).expect("default has 0 cols").is_empty());
}

#[tokio::test]
async fn feature9_local_media_scan_subtitle_edit_and_prune() {
    use core_rust::models::UpdateLocalMediaInput;

    let dir = tempdir().expect("tempdir");
    let media_dir = dir.path().join("my_media");
    let sub_dir = media_dir.join("anime");
    std::fs::create_dir_all(&sub_dir).expect("mkdir");

    let movie_path = media_dir.join("Inception.2010.1080p.BluRay.mp4");
    let movie_sub = media_dir.join("Inception.2010.1080p.BluRay.srt");
    let anime_path = sub_dir.join("[SubsPlease] Sousou no Frieren - 01 (1080p).mkv");
    let music_path = media_dir.join("YOASOBI - Idol.mp3");

    std::fs::write(&movie_path, b"FAKE_MP4_MOVIE_DATA").expect("write movie");
    std::fs::write(&movie_sub, b"1\n00:00:01,000 --> 00:00:02,000\nHello\n").expect("write srt");
    std::fs::write(&anime_path, b"FAKE_MKV_ANIME_DATA").expect("write anime");
    std::fs::write(&music_path, b"FAKE_MP3_MUSIC_DATA").expect("write music");

    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // 1. Register folder & scan recursively (offline mode: auto_match = false)
    let folder = engine
        .add_local_folder(media_dir.to_string_lossy().to_string(), None, true)
        .expect("add folder");
    assert_eq!(folder.media_type, "auto");

    let scan = engine
        .scan_local_folder(folder.folder_id.clone(), false, true)
        .await
        .expect("scan folder");
    assert_eq!(scan.scanned_files, 3);
    assert_eq!(scan.added_or_updated, 3);
    assert_eq!(scan.pruned_missing, 0);

    // 2. Verify auto-detected types, smart filename parsing & companion .srt attachment
    let all = engine.list_local_media(None, None).expect("list all");
    assert_eq!(all.len(), 3);

    let movie = all
        .iter()
        .find(|i| i.extension == "mp4")
        .expect("movie item");
    assert_eq!(movie.media_type, "movie");
    assert_eq!(movie.title, "Inception");
    assert_eq!(movie.release_year, Some(2010));
    assert!(
        movie
            .subtitle_path
            .as_deref()
            .unwrap_or("")
            .ends_with(".srt"),
        "expected companion .srt auto-attached"
    );

    let anime = all
        .iter()
        .find(|i| i.extension == "mkv")
        .expect("anime item");
    assert_eq!(anime.media_type, "anime");
    assert!(anime.title.to_lowercase().contains("frieren"));
    assert_eq!(anime.episode_label.as_deref(), Some("Episode 01"));

    let music = all
        .iter()
        .find(|i| i.extension == "mp3")
        .expect("music item");
    assert_eq!(music.media_type, "music");
    assert_eq!(music.artist.as_deref(), Some("YOASOBI"));
    assert_eq!(music.title, "Idol");

    // 3. Manual metadata edit + search filter
    let edited = engine
        .update_local_media(
            movie.local_id.clone(),
            UpdateLocalMediaInput {
                title: Some("Inception (IMAX Remaster)".into()),
                media_type: None,
                artist: None,
                album: None,
                episode_label: None,
                overview: Some("Dream heist sci-fi thriller".into()),
                poster_url: Some("https://img.test/inception.jpg".into()),
                release_year: Some(2010),
                subtitle_path: None,
            },
        )
        .expect("edit movie");
    assert_eq!(edited.title, "Inception (IMAX Remaster)");
    assert_eq!(edited.metadata_provider.as_deref(), Some("manual"));

    let filtered = engine
        .list_local_media(Some("movie".into()), Some("IMAX".into()))
        .expect("search local");
    assert_eq!(filtered.len(), 1);

    // 4. Delete one physical file and rescan with prune_missing = true
    std::fs::remove_file(&music_path).expect("remove mp3");
    let rescan = engine
        .scan_local_folder(folder.folder_id.clone(), false, true)
        .await
        .expect("rescan");
    assert_eq!(rescan.scanned_files, 2);
    assert_eq!(rescan.pruned_missing, 1);
    assert_eq!(engine.list_local_media(None, None).expect("after prune").len(), 2);
}
