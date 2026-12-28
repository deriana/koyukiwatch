use std::collections::HashMap;
use std::path::Path;

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::config;
use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::{DownloadJob, PlaybackTarget, WatchHistoryItem};
use crate::subtitle;

/// Spawns a background chunked download to `<download_id>.part` and atomically renames on completion.
pub async fn start_download(
    db: &Database,
    client: &reqwest::Client,
    data_dir: &Path,
    media_id: &str,
    episode_id: &str,
    stream_url: &str,
    headers: HashMap<String, String>,
) -> Result<String, CoreError> {
    let parsed_url = config::validate_http_url(stream_url)?;
    let ext = infer_extension(parsed_url.path());

    let download_id = Uuid::new_v4().to_string();
    let downloads_dir = data_dir.join("downloads");
    let final_path = downloads_dir.join(format!("{download_id}.{ext}"));
    let part_path = downloads_dir.join(format!("{download_id}.part"));

    let final_path_str = final_path.to_string_lossy().to_string();
    let now = now_unix_secs();

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO downloads (
                download_id, media_id, episode_id, local_path,
                file_size_bytes, downloaded_bytes, status, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, 0, 0, 'queued', ?5, ?5)",
            rusqlite::params![download_id, media_id, episode_id, final_path_str, now],
        )?;
        Ok(())
    })?;

    let db_bg = db.clone();
    let client_bg = client.clone();
    let id_bg = download_id.clone();

    tokio::spawn(async move {
        let res = run_chunked_download(
            &db_bg,
            &client_bg,
            &id_bg,
            parsed_url,
            headers,
            &part_path,
            &final_path,
        )
        .await;

        if res.is_err() {
            let _ = tokio::fs::remove_file(&part_path).await;
            let _ = update_download_status(&db_bg, &id_bg, "failed", None, None);
        }
    });

    Ok(download_id)
}

async fn run_chunked_download(
    db: &Database,
    client: &reqwest::Client,
    download_id: &str,
    url: url::Url,
    headers: HashMap<String, String>,
    part_path: &Path,
    final_path: &Path,
) -> Result<(), CoreError> {
    update_download_status(db, download_id, "downloading", None, None)?;

    let mut header_map = HeaderMap::new();
    for (k, v) in headers {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(&v),
        ) {
            header_map.insert(name, val);
        }
    }

    let resp = client
        .get(url)
        .headers(header_map)
        .send()
        .await?
        .error_for_status()?;

    let total_size = resp.content_length().map(|len| len as i64);
    if total_size.is_some() {
        update_download_status(db, download_id, "downloading", total_size, Some(0))?;
    }

    let mut file = tokio::fs::File::create(part_path).await?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: i64 = 0;
    let mut since_last_db_update: i64 = 0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res?;
        file.write_all(&chunk).await?;
        let chunk_len = chunk.len() as i64;
        downloaded += chunk_len;
        since_last_db_update += chunk_len;

        if since_last_db_update >= 262_144 {
            since_last_db_update = 0;
            update_download_status(db, download_id, "downloading", total_size, Some(downloaded))?;
        }
    }

    file.flush().await?;
    drop(file);

    tokio::fs::rename(part_path, final_path).await?;
    let final_total = total_size.unwrap_or(downloaded);
    update_download_status(
        db,
        download_id,
        "completed",
        Some(final_total),
        Some(downloaded),
    )?;
    Ok(())
}

fn update_download_status(
    db: &Database,
    download_id: &str,
    status: &str,
    file_size_bytes: Option<i64>,
    downloaded_bytes: Option<i64>,
) -> Result<(), CoreError> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE downloads SET
                status = ?1,
                file_size_bytes = COALESCE(?2, file_size_bytes),
                downloaded_bytes = COALESCE(?3, downloaded_bytes),
                updated_at = ?4
             WHERE download_id = ?5",
            rusqlite::params![status, file_size_bytes, downloaded_bytes, now, download_id],
        )?;
        Ok(())
    })
}

/// Returns current status and byte progress for a download job.
pub fn get_download_status(db: &Database, download_id: &str) -> Result<DownloadJob, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT download_id, media_id, episode_id, local_path,
                    file_size_bytes, downloaded_bytes, status
             FROM downloads
             WHERE download_id = ?1",
        )?;
        let mut rows = stmt.query([download_id])?;
        if let Some(row) = rows.next()? {
            Ok(DownloadJob {
                download_id: row.get(0)?,
                media_id: row.get(1)?,
                episode_id: row.get(2)?,
                local_path: row.get(3)?,
                file_size_bytes: row.get(4)?,
                downloaded_bytes: row.get(5)?,
                status: row.get(6)?,
            })
        } else {
            Err(CoreError::NotFound {
                msg: format!("Download '{download_id}' not found"),
            })
        }
    })
}

/// Lists download jobs, optionally filtered by status (e.g., `"completed"`).
pub fn list_downloads(
    db: &Database,
    status_filter: Option<&str>,
) -> Result<Vec<DownloadJob>, CoreError> {
    db.with_conn(|conn| {
        let mut jobs = Vec::new();
        if let Some(status) = status_filter {
            let mut stmt = conn.prepare(
                "SELECT download_id, media_id, episode_id, local_path,
                        file_size_bytes, downloaded_bytes, status
                 FROM downloads
                 WHERE status = ?1
                 ORDER BY updated_at DESC",
            )?;
            let rows = stmt.query_map([status], |row| {
                Ok(DownloadJob {
                    download_id: row.get(0)?,
                    media_id: row.get(1)?,
                    episode_id: row.get(2)?,
                    local_path: row.get(3)?,
                    file_size_bytes: row.get(4)?,
                    downloaded_bytes: row.get(5)?,
                    status: row.get(6)?,
                })
            })?;
            for item in rows {
                jobs.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT download_id, media_id, episode_id, local_path,
                        file_size_bytes, downloaded_bytes, status
                 FROM downloads
                 ORDER BY updated_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(DownloadJob {
                    download_id: row.get(0)?,
                    media_id: row.get(1)?,
                    episode_id: row.get(2)?,
                    local_path: row.get(3)?,
                    file_size_bytes: row.get(4)?,
                    downloaded_bytes: row.get(5)?,
                    status: row.get(6)?,
                })
            })?;
            for item in rows {
                jobs.push(item?);
            }
        }
        Ok(jobs)
    })
}

/// Deletes video file, managed subtitle files (`is_managed_file = 1`), and DB records transactionally.
pub async fn delete_download(db: &Database, download_id: &str) -> Result<(), CoreError> {
    let (local_path, media_id, episode_id, managed_subs) = db.with_conn(|conn| {
        let (local_path, media_id, episode_id): (String, String, String) = conn
            .query_row(
                "SELECT local_path, media_id, episode_id FROM downloads WHERE download_id = ?1",
                [download_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound {
                    msg: format!("Download '{download_id}' not found"),
                },
                other => CoreError::from(other),
            })?;

        let mut stmt = conn.prepare(
            "SELECT local_path FROM subtitles
             WHERE media_id = ?1 AND episode_id = ?2 AND is_managed_file = 1",
        )?;
        let rows = stmt.query_map(rusqlite::params![media_id, episode_id], |row| {
            row.get::<_, String>(0)
        })?;
        let mut subs = Vec::new();
        for p in rows {
            subs.push(p?);
        }
        Ok((local_path, media_id, episode_id, subs))
    })?;

    remove_if_exists(Path::new(&local_path)).await?;
    let part_path = Path::new(&local_path).with_extension("part");
    remove_if_exists(&part_path).await?;
    for sub_path in managed_subs {
        remove_if_exists(Path::new(&sub_path)).await?;
    }

    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM subtitles WHERE media_id = ?1 AND episode_id = ?2 AND is_managed_file = 1",
            rusqlite::params![media_id, episode_id],
        )?;
        tx.execute(
            "DELETE FROM downloads WHERE download_id = ?1",
            [download_id],
        )?;
        tx.commit()?;
        Ok(())
    })
}

async fn remove_if_exists(path: &Path) -> Result<(), CoreError> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(CoreError::from(e)),
    }
}

/// Upserts the latest playback position into `watch_history`.
pub fn save_watch_progress(
    db: &Database,
    media_id: &str,
    episode_id: &str,
    pos_ms: i64,
    dur_ms: i64,
) -> Result<(), CoreError> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO watch_history (media_id, episode_id, last_position_ms, duration_ms, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(media_id, episode_id) DO UPDATE SET
                last_position_ms = excluded.last_position_ms,
                duration_ms = excluded.duration_ms,
                updated_at = excluded.updated_at",
            rusqlite::params![media_id, episode_id, pos_ms, dur_ms, now],
        )?;
        Ok(())
    })
}

/// Lists recent watch history entries ordered by `updated_at DESC`.
pub fn list_watch_history(db: &Database, limit: u32) -> Result<Vec<WatchHistoryItem>, CoreError> {
    let cap = if limit == 0 { 20 } else { limit.min(200) };
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT media_id, episode_id, last_position_ms, duration_ms, updated_at
             FROM watch_history
             ORDER BY updated_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([cap], |row| {
            Ok(WatchHistoryItem {
                media_id: row.get(0)?,
                episode_id: row.get(1)?,
                last_position_ms: row.get(2)?,
                duration_ms: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    })
}

/// Removes an item from `watch_history`.
pub fn delete_watch_history(
    db: &Database,
    media_id: &str,
    episode_id: &str,
) -> Result<(), CoreError> {
    db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM watch_history WHERE media_id = ?1 AND episode_id = ?2",
            rusqlite::params![media_id, episode_id],
        )?;
        Ok(())
    })
}

/// Resolves playback target: prioritizes intact local downloaded files over `fallback_stream`.
pub fn resolve_playback(
    db: &Database,
    media_id: &str,
    episode_id: &str,
    fallback_stream: &str,
) -> Result<PlaybackTarget, CoreError> {
    let resume_position_ms: i64 = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT last_position_ms FROM watch_history WHERE media_id = ?1 AND episode_id = ?2",
        )?;
        let mut rows = stmt.query(rusqlite::params![media_id, episode_id])?;
        if let Some(row) = rows.next()? {
            Ok(row.get(0)?)
        } else {
            Ok(0)
        }
    })?;

    let subtitles = subtitle::list_subtitles(db, media_id, episode_id)?;

    let completed: Option<(String, String)> = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT download_id, local_path FROM downloads
             WHERE media_id = ?1 AND episode_id = ?2 AND status = 'completed'
             ORDER BY updated_at DESC LIMIT 1",
        )?;
        let mut rows = stmt.query(rusqlite::params![media_id, episode_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some((row.get(0)?, row.get(1)?)))
        } else {
            Ok(None)
        }
    })?;

    if let Some((download_id, local_path)) = completed {
        if Path::new(&local_path).exists() {
            return Ok(PlaybackTarget {
                is_local: true,
                uri: to_file_uri(&local_path),
                headers: HashMap::new(),
                subtitles,
                resume_position_ms,
            });
        } else {
            // File was deleted externally; mark DB row failed and fall back to online stream
            let _ = update_download_status(db, &download_id, "failed", None, None);
        }
    }

    Ok(PlaybackTarget {
        is_local: false,
        uri: fallback_stream.to_string(),
        headers: HashMap::new(),
        subtitles,
        resume_position_ms,
    })
}

fn infer_extension(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.ends_with(".mkv") {
        "mkv"
    } else if lower.ends_with(".webm") {
        "webm"
    } else {
        "mp4"
    }
}

fn to_file_uri(local_path: &str) -> String {
    if let Ok(url) = url::Url::from_file_path(local_path) {
        url.to_string()
    } else {
        format!("file://{}", local_path.replace('\\', "/"))
    }
}
