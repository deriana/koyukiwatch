use std::path::Path;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::{CacheCleanResult, LyricsResult, StorageSummary};
use crate::music::lyrics::parse_lrc;

/// Summarizes local disk usage across `downloads/`, `subtitles/`, and SQLite files + cache counts.
pub fn get_storage_summary(db: &Database, data_dir: &Path) -> Result<StorageSummary, CoreError> {
    let (downloads_bytes, downloads_count) = dir_usage(&data_dir.join("downloads"));
    let (uploads_bytes, _uploads_count) = dir_usage(&data_dir.join("uploads"));
    let (subtitles_bytes, subtitles_count) = dir_usage(&data_dir.join("subtitles"));

    let mut db_bytes = 0i64;
    for fname in ["engine.db", "engine.db-wal", "engine.db-shm"] {
        if let Ok(meta) = std::fs::metadata(data_dir.join(fname)) {
            db_bytes += meta.len() as i64;
        }
    }

    let (metadata_cache_count, lyrics_cache_count) = db.with_conn(|conn| {
        let m_cnt: i64 =
            conn.query_row("SELECT COUNT(*) FROM metadata_cache", [], |row| row.get(0))?;
        let l_cnt: i64 =
            conn.query_row("SELECT COUNT(*) FROM lyrics_cache", [], |row| row.get(0))?;
        Ok((m_cnt, l_cnt))
    })?;

    Ok(StorageSummary {
        downloads_bytes,
        downloads_count,
        subtitles_bytes,
        subtitles_count,
        db_bytes,
        metadata_cache_count,
        lyrics_cache_count,
        total_bytes: downloads_bytes + uploads_bytes + subtitles_bytes + db_bytes,
    })
}

/// Removes expired `metadata_cache` rows and vacuums SQLite to reclaim disk space.
pub fn clean_expired_cache(db: &Database) -> Result<CacheCleanResult, CoreError> {
    let now = now_unix_secs();
    let removed = db.with_conn(|conn| {
        let count = conn.execute(
            "DELETE FROM metadata_cache WHERE expires_at <= ?1",
            [now],
        )? as i64;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;");
        Ok(count)
    })?;

    Ok(CacheCleanResult {
        expired_metadata_removed: removed,
        vacuumed: true,
    })
}

pub fn lyrics_cache_key(track_name: &str, artist_name: Option<&str>) -> String {
    let artist = artist_name.unwrap_or("").trim().to_lowercase();
    let track = track_name.trim().to_lowercase();
    format!("{artist}:{track}")
}

/// Reads cached offline synced/plain lyrics from SQLite.
pub fn get_cached_lyrics(
    db: &Database,
    track_name: &str,
    artist_name: Option<&str>,
) -> Result<Option<LyricsResult>, CoreError> {
    let key = lyrics_cache_key(track_name, artist_name);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT track_name, artist_name, album_name, duration_secs, plain_lyrics, synced_lyrics
             FROM lyrics_cache
             WHERE cache_key = ?1",
        )?;
        let mut rows = stmt.query([key])?;
        if let Some(row) = rows.next()? {
            let synced_lyrics: Option<String> = row.get(5)?;
            let synced_lines = synced_lyrics
                .as_deref()
                .map(parse_lrc)
                .unwrap_or_default();
            Ok(Some(LyricsResult {
                track_name: row.get(0)?,
                artist_name: row.get(1)?,
                album_name: row.get(2)?,
                duration_secs: row.get(3)?,
                instrumental: false,
                plain_lyrics: row.get(4)?,
                synced_lyrics,
                synced_lines,
            }))
        } else {
            Ok(None)
        }
    })
}

/// Saves fetched synced/plain lyrics into SQLite for offline music playback.
pub fn save_cached_lyrics(
    db: &Database,
    track_query: &str,
    artist_query: Option<&str>,
    lyrics: &LyricsResult,
) -> Result<(), CoreError> {
    let key = lyrics_cache_key(track_query, artist_query);
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO lyrics_cache (
                cache_key, track_name, artist_name, album_name, duration_secs,
                plain_lyrics, synced_lyrics, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(cache_key) DO UPDATE SET
                track_name = excluded.track_name,
                artist_name = excluded.artist_name,
                album_name = excluded.album_name,
                duration_secs = excluded.duration_secs,
                plain_lyrics = excluded.plain_lyrics,
                synced_lyrics = excluded.synced_lyrics,
                updated_at = excluded.updated_at",
            rusqlite::params![
                key,
                lyrics.track_name,
                lyrics.artist_name,
                lyrics.album_name,
                lyrics.duration_secs,
                lyrics.plain_lyrics,
                lyrics.synced_lyrics,
                now,
            ],
        )?;
        Ok(())
    })
}

fn dir_usage(dir: &Path) -> (i64, i64) {
    let mut bytes = 0i64;
    let mut count = 0i64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    bytes += meta.len() as i64;
                    count += 1;
                } else if meta.is_dir() {
                    let (sub_b, sub_c) = dir_usage(&entry.path());
                    bytes += sub_b;
                    count += sub_c;
                }
            }
        }
    }
    (bytes, count)
}
