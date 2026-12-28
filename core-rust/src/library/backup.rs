use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::config;
use crate::db::{now_unix_secs, Database};
use crate::download;
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::library::{collections, favorites};
use crate::models::{
    BackupImportSummary, CollectionItemEntry, CollectionSummary, LibraryItem, ScrapingSource,
    WatchHistoryItem,
};

#[derive(Debug, Serialize, Deserialize)]
struct BackupPayload {
    version: u32,
    exported_at: i64,
    collections: Vec<CollectionSummary>,
    collection_items: Vec<CollectionItemEntry>,
    library_items: Vec<LibraryItem>,
    watch_history: Vec<WatchHistoryItem>,
    scraping_sources: Vec<ScrapingSource>,
    settings: HashMap<String, String>,
}

const EXCLUDED_SECRET_KEYS: &[&str] = &["tmdb_api_key"];

/// Exports all unified local data (collections, library, history, sources, non-secret settings) as JSON.
pub fn export_backup_json(db: &Database) -> Result<String, CoreError> {
    let cols = collections::list_collections(db, None)?;
    let mut col_items = Vec::new();
    for c in &cols {
        col_items.extend(collections::list_collection_items(db, &c.collection_id, None)?);
    }
    let library_items = favorites::list_library(db, None, None, false)?;
    let watch_history = download::list_watch_history(db, 200)?;
    let scraping_sources = config::list_sources(db)?;

    let settings = db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = HashMap::new();
        for item in rows {
            let (k, v) = item?;
            if !EXCLUDED_SECRET_KEYS.contains(&k.as_str()) {
                map.insert(k, v);
            }
        }
        Ok(map)
    })?;

    let payload = BackupPayload {
        version: 1,
        exported_at: now_unix_secs(),
        collections: cols,
        collection_items: col_items,
        library_items,
        watch_history,
        scraping_sources,
        settings,
    };

    serde_json::to_string_pretty(&payload).map_err(CoreError::from)
}

/// Atomically imports a JSON backup (either merging into existing data or replacing user tables).
pub fn import_backup_json(
    db: &Database,
    backup_json: &str,
    merge: bool,
) -> Result<BackupImportSummary, CoreError> {
    let payload: BackupPayload = serde_json::from_str(backup_json)?;
    if payload.version == 0 {
        return Err(CoreError::Config {
            msg: "Invalid backup version".to_string(),
        });
    }

    let pid = active_profile_id(db);
    let now = now_unix_secs();

    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;

        if !merge {
            tx.execute(
                "DELETE FROM collection_items WHERE collection_id IN (SELECT collection_id FROM collections WHERE profile_id = ?1)",
                [&pid],
            )?;
            tx.execute("DELETE FROM collections WHERE profile_id = ?1", [&pid])?;
            tx.execute("DELETE FROM library_items WHERE profile_id = ?1", [&pid])?;
            tx.execute("DELETE FROM watch_history WHERE profile_id = ?1", [&pid])?;
        }

        let mut collections_imported = 0i64;
        for c in &payload.collections {
            tx.execute(
                "INSERT INTO collections (collection_id, profile_id, name, description, kind, cover_url, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(collection_id) DO UPDATE SET
                    name = excluded.name,
                    description = excluded.description,
                    kind = excluded.kind,
                    cover_url = excluded.cover_url,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    c.collection_id,
                    pid,
                    c.name,
                    c.description,
                    c.kind,
                    c.cover_url,
                    c.created_at,
                    c.updated_at,
                ],
            )?;
            collections_imported += 1;
        }

        let mut collection_items_imported = 0i64;
        for item in &payload.collection_items {
            tx.execute(
                "INSERT INTO collection_items (
                    collection_id, media_id, media_type, source_id, title, subtitle,
                    thumbnail_url, page_url, stream_hint, position, added_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(collection_id, media_id) DO UPDATE SET
                    title = excluded.title,
                    subtitle = excluded.subtitle,
                    thumbnail_url = excluded.thumbnail_url,
                    page_url = excluded.page_url,
                    stream_hint = excluded.stream_hint,
                    position = excluded.position",
                rusqlite::params![
                    item.collection_id,
                    item.media_id,
                    item.media_type,
                    item.source_id,
                    item.title,
                    item.subtitle,
                    item.thumbnail_url,
                    item.page_url,
                    item.stream_hint,
                    item.position,
                    item.added_at,
                ],
            )?;
            collection_items_imported += 1;
        }

        let mut library_imported = 0i64;
        for l in &payload.library_items {
            tx.execute(
                "INSERT INTO library_items (
                    profile_id, media_id, media_type, source_id, title, subtitle, thumbnail_url,
                    page_url, status, is_favorite, user_rating, notes, added_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                ON CONFLICT(profile_id, media_id) DO UPDATE SET
                    status = excluded.status,
                    is_favorite = excluded.is_favorite,
                    user_rating = excluded.user_rating,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    pid,
                    l.media_id,
                    l.media_type,
                    l.source_id,
                    l.title,
                    l.subtitle,
                    l.thumbnail_url,
                    l.page_url,
                    l.status,
                    if l.is_favorite { 1i64 } else { 0i64 },
                    l.user_rating,
                    l.notes,
                    l.added_at,
                    l.updated_at,
                ],
            )?;
            library_imported += 1;
        }

        let mut history_imported = 0i64;
        for h in &payload.watch_history {
            tx.execute(
                "INSERT INTO watch_history (
                    profile_id, media_id, episode_id, last_position_ms, duration_ms, updated_at,
                    media_type, source_id, title, thumbnail_url, page_url, play_count, is_completed
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(profile_id, media_id, episode_id) DO UPDATE SET
                    last_position_ms = excluded.last_position_ms,
                    duration_ms = excluded.duration_ms,
                    updated_at = MAX(watch_history.updated_at, excluded.updated_at),
                    play_count = MAX(watch_history.play_count, excluded.play_count),
                    is_completed = MAX(watch_history.is_completed, excluded.is_completed)",
                rusqlite::params![
                    pid,
                    h.media_id,
                    h.episode_id,
                    h.last_position_ms,
                    h.duration_ms,
                    h.updated_at,
                    h.media_type,
                    h.source_id,
                    h.title,
                    h.thumbnail_url,
                    h.page_url,
                    h.play_count,
                    if h.is_completed { 1i64 } else { 0i64 },
                ],
            )?;
            history_imported += 1;
        }

        let mut sources_imported = 0i64;
        for s in &payload.scraping_sources {
            tx.execute(
                "INSERT INTO scraping_sources (
                    source_id, category, base_url, search_path_template,
                    item_selector, title_selector, link_selector, poster_selector, is_enabled, last_checked_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(source_id) DO UPDATE SET
                    base_url = excluded.base_url,
                    search_path_template = excluded.search_path_template,
                    is_enabled = excluded.is_enabled,
                    last_checked_at = excluded.last_checked_at",
                rusqlite::params![
                    s.source_id,
                    s.category,
                    s.base_url,
                    s.search_path_template,
                    s.item_selector,
                    s.title_selector,
                    s.link_selector,
                    s.poster_selector,
                    if s.is_enabled { 1i64 } else { 0i64 },
                    now,
                ],
            )?;
            sources_imported += 1;
        }

        let mut settings_imported = 0i64;
        for (k, v) in &payload.settings {
            if EXCLUDED_SECRET_KEYS.contains(&k.as_str()) {
                continue;
            }
            tx.execute(
                "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                rusqlite::params![k, v, now],
            )?;
            settings_imported += 1;
        }

        tx.commit()?;
        Ok(BackupImportSummary {
            collections_imported,
            collection_items_imported,
            library_imported,
            history_imported,
            sources_imported,
            settings_imported,
        })
    })
}
