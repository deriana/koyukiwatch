use core_rust::CoreEngine;
use rusqlite::Connection;
use tempfile::tempdir;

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
