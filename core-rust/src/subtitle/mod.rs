use std::path::Path;

use uuid::Uuid;

use crate::config;
use crate::db::Database;
use crate::error::CoreError;
use crate::models::LocalSubtitle;

/// Validates that a file path or URL ends with `.srt` or `.vtt`.
pub fn validate_subtitle_format(path_or_url: &str) -> Result<&'static str, CoreError> {
    let clean = path_or_url.split('?').next().unwrap_or(path_or_url);
    let lower = clean.to_lowercase();
    if lower.ends_with(".srt") {
        Ok("srt")
    } else if lower.ends_with(".vtt") {
        Ok("vtt")
    } else {
        Err(CoreError::Config {
            msg: format!("Unsupported subtitle format (only .srt and .vtt are allowed): {path_or_url}"),
        })
    }
}

/// Registers a user-provided local `.srt` or `.vtt` subtitle file (`is_managed_file = 0`).
pub fn attach_local_subtitle(
    db: &Database,
    media_id: &str,
    episode_id: &str,
    lang: &str,
    file_path: &str,
) -> Result<String, CoreError> {
    let format = validate_subtitle_format(file_path)?;
    let path = Path::new(file_path);
    if !path.is_file() {
        return Err(CoreError::NotFound {
            msg: format!("Subtitle file not found at '{file_path}'"),
        });
    }

    let sub_id = Uuid::new_v4().to_string();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO subtitles (sub_id, media_id, episode_id, language, local_path, format, is_managed_file)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            rusqlite::params![sub_id, media_id, episode_id, lang, file_path, format],
        )?;
        Ok(sub_id)
    })
}

/// Downloads an external `.srt` or `.vtt` subtitle into `<data_dir>/subtitles/` (`is_managed_file = 1`).
pub async fn download_subtitle(
    db: &Database,
    client: &reqwest::Client,
    data_dir: &Path,
    media_id: &str,
    episode_id: &str,
    lang: &str,
    sub_url: &str,
) -> Result<String, CoreError> {
    let parsed = config::validate_http_url(sub_url)?;
    let format = validate_subtitle_format(parsed.path())?;

    let bytes = client
        .get(parsed)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let sub_id = Uuid::new_v4().to_string();
    let dest_path = data_dir.join("subtitles").join(format!("{sub_id}.{format}"));
    tokio::fs::write(&dest_path, &bytes).await?;

    let local_path = dest_path.to_string_lossy().to_string();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO subtitles (sub_id, media_id, episode_id, language, local_path, format, is_managed_file)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
            rusqlite::params![sub_id, media_id, episode_id, lang, local_path, format],
        )?;
        Ok(sub_id)
    })
}

/// Lists all registered subtitles for a given `(media_id, episode_id)` pair.
pub fn list_subtitles(
    db: &Database,
    media_id: &str,
    episode_id: &str,
) -> Result<Vec<LocalSubtitle>, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT sub_id, language, local_path, format
             FROM subtitles
             WHERE media_id = ?1 AND episode_id = ?2",
        )?;
        let rows = stmt.query_map(rusqlite::params![media_id, episode_id], |row| {
            Ok(LocalSubtitle {
                sub_id: row.get(0)?,
                language: row.get(1)?,
                local_path: row.get(2)?,
                format: row.get(3)?,
            })
        })?;
        let mut subs = Vec::new();
        for item in rows {
            subs.push(item?);
        }
        Ok(subs)
    })
}
