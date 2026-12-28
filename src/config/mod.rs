pub mod defaults;

use std::collections::HashMap;

use serde::Deserialize;
use url::Url;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::ScrapingSource;

#[derive(Debug, Deserialize)]
struct RemoteConfigPayload {
    config_version: u32,
    #[allow(dead_code)]
    updated_at: Option<String>,
    sources: HashMap<String, RemoteSourcePatch>,
}

#[derive(Debug, Deserialize)]
struct RemoteSourcePatch {
    base_url: String,
    search_path_template: Option<String>,
    item_selector: Option<String>,
    title_selector: Option<String>,
    link_selector: Option<String>,
    poster_selector: Option<String>,
    is_enabled: Option<bool>,
    category: Option<String>,
}

/// Validates that `raw_url` is a valid HTTP/HTTPS URL and returns its normalized string.
pub fn validate_http_url(raw_url: &str) -> Result<Url, CoreError> {
    let parsed = Url::parse(raw_url.trim())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(CoreError::Config {
            msg: format!("URL must use http or https scheme: {raw_url}"),
        });
    }
    Ok(parsed)
}

/// Reads a setting value by key.
pub fn get_setting(db: &Database, key: &str) -> Result<Option<String>, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        if let Some(row) = rows.next()? {
            let val: String = row.get(0)?;
            Ok(Some(val))
        } else {
            Ok(None)
        }
    })
}

/// Upserts a setting when `value` is `Some`, or deletes it when `None`.
pub fn set_setting(
    db: &Database,
    key: &str,
    value: Option<String>,
) -> Result<Option<String>, CoreError> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        match value {
            Some(ref val) => {
                conn.execute(
                    "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                    rusqlite::params![key, val, now],
                )?;
            }
            None => {
                conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
            }
        }
        Ok(value)
    })
}

/// Validates `new_url` and updates `base_url` for the given `source_id`.
pub fn update_source_url(db: &Database, source_id: &str, new_url: &str) -> Result<(), CoreError> {
    let parsed = validate_http_url(new_url)?;
    let normalized = parsed.as_str().trim_end_matches('/').to_string();
    let now = now_unix_secs();

    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE scraping_sources SET base_url = ?1, last_checked_at = ?2 WHERE source_id = ?3",
            rusqlite::params![normalized, now, source_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Scraping source '{source_id}' not found"),
            });
        }
        Ok(())
    })
}

/// Lists all configured scraping sources.
pub fn list_sources(db: &Database) -> Result<Vec<ScrapingSource>, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT source_id, category, base_url, search_path_template,
                    item_selector, title_selector, link_selector, poster_selector, is_enabled
             FROM scraping_sources
             ORDER BY source_id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let enabled_int: i64 = row.get(8)?;
            Ok(ScrapingSource {
                source_id: row.get(0)?,
                category: row.get(1)?,
                base_url: row.get(2)?,
                search_path_template: row.get(3)?,
                item_selector: row.get(4)?,
                title_selector: row.get(5)?,
                link_selector: row.get(6)?,
                poster_selector: row.get(7)?,
                is_enabled: enabled_int != 0,
            })
        })?;

        let mut sources = Vec::new();
        for item in rows {
            sources.push(item?);
        }
        Ok(sources)
    })
}

/// Fetches a single scraping source by ID.
pub fn get_source(db: &Database, source_id: &str) -> Result<ScrapingSource, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT source_id, category, base_url, search_path_template,
                    item_selector, title_selector, link_selector, poster_selector, is_enabled
             FROM scraping_sources
             WHERE source_id = ?1",
        )?;
        let mut rows = stmt.query([source_id])?;
        if let Some(row) = rows.next()? {
            let enabled_int: i64 = row.get(8)?;
            Ok(ScrapingSource {
                source_id: row.get(0)?,
                category: row.get(1)?,
                base_url: row.get(2)?,
                search_path_template: row.get(3)?,
                item_selector: row.get(4)?,
                title_selector: row.get(5)?,
                link_selector: row.get(6)?,
                poster_selector: row.get(7)?,
                is_enabled: enabled_int != 0,
            })
        } else {
            Err(CoreError::NotFound {
                msg: format!("Scraping source '{source_id}' not found"),
            })
        }
    })
}

/// Fetches remote config JSON and atomically applies updates only if `config_version` is newer.
pub async fn sync_remote_config(
    db: &Database,
    client: &reqwest::Client,
    config_url: &str,
) -> Result<u32, CoreError> {
    let url = validate_http_url(config_url)?;
    let resp = client.get(url).send().await?.error_for_status()?;
    let payload: RemoteConfigPayload = resp.json().await?;

    let current_version: u32 = get_setting(db, "remote_config_version")?
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);

    if payload.config_version <= current_version {
        return Ok(current_version);
    }

    // Validate all URLs before starting transaction
    let mut validated_sources = Vec::with_capacity(payload.sources.len());
    for (source_id, patch) in payload.sources {
        let parsed = validate_http_url(&patch.base_url)?;
        let normalized_base = parsed.as_str().trim_end_matches('/').to_string();
        validated_sources.push((source_id, normalized_base, patch));
    }

    let now = now_unix_secs();
    let new_version = payload.config_version;

    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        for (source_id, normalized_base, patch) in validated_sources {
            let exists: bool = tx
                .query_row(
                    "SELECT COUNT(*) FROM scraping_sources WHERE source_id = ?1",
                    [&source_id],
                    |row| row.get::<_, i64>(0),
                )
                .map(|c| c > 0)?;

            if exists {
                tx.execute(
                    "UPDATE scraping_sources SET
                        base_url = ?1,
                        search_path_template = COALESCE(?2, search_path_template),
                        item_selector = COALESCE(?3, item_selector),
                        title_selector = COALESCE(?4, title_selector),
                        link_selector = COALESCE(?5, link_selector),
                        poster_selector = COALESCE(?6, poster_selector),
                        is_enabled = COALESCE(?7, is_enabled),
                        last_checked_at = ?8
                     WHERE source_id = ?9",
                    rusqlite::params![
                        normalized_base,
                        patch.search_path_template,
                        patch.item_selector,
                        patch.title_selector,
                        patch.link_selector,
                        patch.poster_selector,
                        patch.is_enabled.map(|b| if b { 1i64 } else { 0i64 }),
                        now,
                        source_id,
                    ],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO scraping_sources (
                        source_id, category, base_url, search_path_template,
                        item_selector, title_selector, link_selector, poster_selector,
                        is_enabled, last_checked_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    rusqlite::params![
                        source_id,
                        patch.category.unwrap_or_else(|| "movie".to_string()),
                        normalized_base,
                        patch
                            .search_path_template
                            .unwrap_or_else(|| "/?s={query}".to_string()),
                        patch.item_selector,
                        patch.title_selector,
                        patch.link_selector,
                        patch.poster_selector,
                        if patch.is_enabled.unwrap_or(true) { 1i64 } else { 0i64 },
                        now,
                    ],
                )?;
            }
        }

        tx.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            rusqlite::params!["remote_config_version", new_version.to_string(), now],
        )?;

        tx.commit()?;
        Ok(new_version)
    })
}
