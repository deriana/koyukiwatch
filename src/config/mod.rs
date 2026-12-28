pub mod defaults;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Deserialize;
use url::Url;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::{ScrapingSource, SourcePingResult};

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

/// Updates `base_url`, `search_path_template`, and/or `is_enabled` for a scraping source.
pub fn update_source(
    db: &Database,
    source_id: &str,
    base_url: Option<String>,
    search_path_template: Option<String>,
    is_enabled: Option<bool>,
) -> Result<ScrapingSource, CoreError> {
    let normalized_url = match base_url {
        Some(ref raw) if !raw.trim().is_empty() => {
            let parsed = validate_http_url(raw)?;
            Some(parsed.as_str().trim_end_matches('/').to_string())
        }
        Some(_) => Some(String::new()),
        None => None,
    };
    let now = now_unix_secs();

    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE scraping_sources SET
                base_url = COALESCE(?1, base_url),
                search_path_template = COALESCE(?2, search_path_template),
                is_enabled = COALESCE(?3, is_enabled),
                last_checked_at = ?4
             WHERE source_id = ?5",
            rusqlite::params![
                normalized_url,
                search_path_template,
                is_enabled.map(|b| if b { 1i64 } else { 0i64 }),
                now,
                source_id,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Scraping source '{source_id}' not found"),
            });
        }
        Ok(())
    })?;

    get_source(db, source_id)
}

/// Pings a single scraping source to check reachability, HTTP status, latency, and domain redirects.
/// Automatically saves the redirected origin into SQLite when `auto_save_redirect` is enabled and response is 2xx.
pub async fn ping_source(
    db: &Database,
    client: &reqwest::Client,
    source_id: &str,
) -> Result<SourcePingResult, CoreError> {
    let source = get_source(db, source_id)?;
    Ok(ping_source_item(db, client, source).await)
}

/// Concurrently pings all configured scraping sources.
pub async fn ping_all_sources(
    db: &Database,
    client: &reqwest::Client,
) -> Result<Vec<SourcePingResult>, CoreError> {
    let sources = list_sources(db)?;
    let futs = sources
        .into_iter()
        .map(|src| ping_source_item(db, client, src));
    Ok(futures_util::future::join_all(futs).await)
}

async fn ping_source_item(
    db: &Database,
    client: &reqwest::Client,
    source: ScrapingSource,
) -> SourcePingResult {
    let start = Instant::now();

    if source.base_url.trim().is_empty() {
        return SourcePingResult {
            source_id: source.source_id,
            category: source.category,
            base_url: source.base_url,
            final_url: None,
            is_enabled: source.is_enabled,
            reachable: false,
            redirected: false,
            http_status: None,
            latency_ms: 0,
            error: Some("base_url is empty".to_string()),
        };
    }

    let parsed = match validate_http_url(&source.base_url) {
        Ok(u) => u,
        Err(err) => {
            return SourcePingResult {
                source_id: source.source_id,
                category: source.category,
                base_url: source.base_url,
                final_url: None,
                is_enabled: source.is_enabled,
                reachable: false,
                redirected: false,
                http_status: None,
                latency_ms: start.elapsed().as_millis() as u64,
                error: Some(err.to_string()),
            };
        }
    };

    let resp_res = client
        .get(parsed.clone())
        .timeout(Duration::from_secs(8))
        .send()
        .await;
    let latency_ms = start.elapsed().as_millis() as u64;

    match resp_res {
        Ok(resp) => {
            let status_code = resp.status().as_u16() as u32;
            let reachable = resp.status().is_success();
            let final_url_parsed = resp.url().clone();
            let final_origin = final_url_parsed.origin().ascii_serialization();
            let orig_origin = parsed.origin().ascii_serialization();
            let redirected = final_origin != "null" && final_origin != orig_origin;

            let mut active_base = source.base_url.clone();
            if reachable && redirected {
                let auto_save = get_setting(db, "auto_save_redirect")
                    .ok()
                    .flatten()
                    .map(|v| v.eq_ignore_ascii_case("true"))
                    .unwrap_or(true);
                if auto_save && update_source_url(db, &source.source_id, &final_origin).is_ok() {
                    active_base = final_origin;
                }
            } else {
                let now = now_unix_secs();
                let _ = db.with_conn(|conn| {
                    conn.execute(
                        "UPDATE scraping_sources SET last_checked_at = ?1 WHERE source_id = ?2",
                        rusqlite::params![now, source.source_id],
                    )?;
                    Ok(())
                });
            }

            let error = if reachable {
                None
            } else {
                Some(format!("HTTP status {status_code}"))
            };

            SourcePingResult {
                source_id: source.source_id,
                category: source.category,
                base_url: active_base,
                final_url: Some(final_url_parsed.to_string()),
                is_enabled: source.is_enabled,
                reachable,
                redirected,
                http_status: Some(status_code),
                latency_ms,
                error,
            }
        }
        Err(err) => SourcePingResult {
            source_id: source.source_id,
            category: source.category,
            base_url: source.base_url,
            final_url: None,
            is_enabled: source.is_enabled,
            reachable: false,
            redirected: false,
            http_status: err.status().map(|s| s.as_u16() as u32),
            latency_ms,
            error: Some(err.to_string()),
        },
    }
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
