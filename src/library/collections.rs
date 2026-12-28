use uuid::Uuid;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::models::{AddCollectionItemInput, CollectionItemEntry, CollectionSummary};

/// Lists all collections/playlists for the active profile, optionally filtered by `kind`.
pub fn list_collections(
    db: &Database,
    kind_filter: Option<&str>,
) -> Result<Vec<CollectionSummary>, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let sql_all = "SELECT c.collection_id, c.name, c.description, c.kind,
                              COALESCE(c.cover_url, (
                                  SELECT ci.thumbnail_url FROM collection_items ci
                                  WHERE ci.collection_id = c.collection_id AND ci.thumbnail_url IS NOT NULL
                                  ORDER BY ci.position ASC LIMIT 1
                              )) AS resolved_cover,
                              (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.collection_id) AS item_count,
                              c.created_at, c.updated_at
                       FROM collections c";

        let mut results = Vec::new();
        if let Some(kind) = kind_filter.filter(|k| !k.trim().is_empty() && !k.eq_ignore_ascii_case("all")) {
            let mut stmt = conn.prepare(&format!("{sql_all} WHERE c.profile_id = ?1 AND c.kind = ?2 ORDER BY c.updated_at DESC"))?;
            let rows = stmt.query_map(rusqlite::params![pid, kind], map_summary)?;
            for item in rows {
                results.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(&format!("{sql_all} WHERE c.profile_id = ?1 ORDER BY c.updated_at DESC"))?;
            let rows = stmt.query_map([&pid], map_summary)?;
            for item in rows {
                results.push(item?);
            }
        }
        Ok(results)
    })
}

fn map_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionSummary> {
    Ok(CollectionSummary {
        collection_id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        kind: row.get(3)?,
        cover_url: row.get(4)?,
        item_count: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

/// Creates a new unified collection/playlist.
pub fn create_collection(
    db: &Database,
    name: &str,
    description: Option<String>,
    kind: Option<String>,
    cover_url: Option<String>,
) -> Result<CollectionSummary, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Config {
            msg: "Collection name cannot be empty".to_string(),
        });
    }
    let collection_id = Uuid::new_v4().to_string();
    let kind_val = kind
        .filter(|k| !k.trim().is_empty())
        .unwrap_or_else(|| "mixed".to_string())
        .to_lowercase();
    let pid = active_profile_id(db);
    let now = now_unix_secs();

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO collections (collection_id, profile_id, name, description, kind, cover_url, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            rusqlite::params![collection_id, pid, trimmed, description, kind_val, cover_url, now],
        )?;
        Ok(())
    })?;

    Ok(CollectionSummary {
        collection_id,
        name: trimmed.to_string(),
        description,
        kind: kind_val,
        cover_url,
        item_count: 0,
        created_at: now,
        updated_at: now,
    })
}

/// Updates collection metadata (name, description, cover_url).
pub fn update_collection(
    db: &Database,
    collection_id: &str,
    name: Option<String>,
    description: Option<String>,
    cover_url: Option<String>,
) -> Result<CollectionSummary, CoreError> {
    if let Some(ref n) = name {
        if n.trim().is_empty() {
            return Err(CoreError::Config {
                msg: "Collection name cannot be empty".to_string(),
            });
        }
    }
    let now = now_unix_secs();

    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE collections SET
                name = COALESCE(?1, name),
                description = COALESCE(?2, description),
                cover_url = COALESCE(?3, cover_url),
                updated_at = ?4
             WHERE collection_id = ?5",
            rusqlite::params![
                name.map(|n| n.trim().to_string()),
                description,
                cover_url,
                now,
                collection_id,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Collection '{collection_id}' not found"),
            });
        }
        Ok(())
    })?;

    get_collection_summary(db, collection_id)
}

fn get_collection_summary(db: &Database, collection_id: &str) -> Result<CollectionSummary, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT c.collection_id, c.name, c.description, c.kind,
                    COALESCE(c.cover_url, (
                        SELECT ci.thumbnail_url FROM collection_items ci
                        WHERE ci.collection_id = c.collection_id AND ci.thumbnail_url IS NOT NULL
                        ORDER BY ci.position ASC LIMIT 1
                    )) AS resolved_cover,
                    (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.collection_id) AS item_count,
                    c.created_at, c.updated_at
             FROM collections c
             WHERE c.collection_id = ?1",
        )?;
        let mut rows = stmt.query([collection_id])?;
        if let Some(row) = rows.next()? {
            Ok(map_summary(row)?)
        } else {
            Err(CoreError::NotFound {
                msg: format!("Collection '{collection_id}' not found"),
            })
        }
    })
}

/// Deletes a collection and cascades deletion of its items.
pub fn delete_collection(db: &Database, collection_id: &str) -> Result<(), CoreError> {
    db.with_conn(|conn| {
        let changed = conn.execute(
            "DELETE FROM collections WHERE collection_id = ?1",
            [collection_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Collection '{collection_id}' not found"),
            });
        }
        Ok(())
    })
}

/// Lists items inside a collection ordered by `position ASC`, optionally filtered by `media_type`.
pub fn list_collection_items(
    db: &Database,
    collection_id: &str,
    media_type_filter: Option<&str>,
) -> Result<Vec<CollectionItemEntry>, CoreError> {
    // Verify collection exists
    let _ = get_collection_summary(db, collection_id)?;

    db.with_conn(|conn| {
        let mut items = Vec::new();
        if let Some(mt) = media_type_filter.filter(|m| !m.trim().is_empty() && !m.eq_ignore_ascii_case("all")) {
            let mut stmt = conn.prepare(
                "SELECT collection_id, media_id, media_type, source_id, title, subtitle,
                        thumbnail_url, page_url, stream_hint, position, added_at
                 FROM collection_items
                 WHERE collection_id = ?1 AND media_type = ?2
                 ORDER BY position ASC, added_at ASC",
            )?;
            let rows = stmt.query_map(rusqlite::params![collection_id, mt], map_item)?;
            for item in rows {
                items.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT collection_id, media_id, media_type, source_id, title, subtitle,
                        thumbnail_url, page_url, stream_hint, position, added_at
                 FROM collection_items
                 WHERE collection_id = ?1
                 ORDER BY position ASC, added_at ASC",
            )?;
            let rows = stmt.query_map([collection_id], map_item)?;
            for item in rows {
                items.push(item?);
            }
        }
        Ok(items)
    })
}

fn map_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionItemEntry> {
    Ok(CollectionItemEntry {
        collection_id: row.get(0)?,
        media_id: row.get(1)?,
        media_type: row.get(2)?,
        source_id: row.get(3)?,
        title: row.get(4)?,
        subtitle: row.get(5)?,
        thumbnail_url: row.get(6)?,
        page_url: row.get(7)?,
        stream_hint: row.get(8)?,
        position: row.get(9)?,
        added_at: row.get(10)?,
    })
}

/// Adds or updates an item in a collection (auto-assigning the next `position` on insert).
pub fn add_collection_item(
    db: &Database,
    collection_id: &str,
    input: AddCollectionItemInput,
) -> Result<CollectionItemEntry, CoreError> {
    let _ = get_collection_summary(db, collection_id)?;
    let now = now_unix_secs();

    let position = db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        let next_pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM collection_items WHERE collection_id = ?1",
                [collection_id],
                |row| row.get(0),
            )?;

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
                stream_hint = excluded.stream_hint",
            rusqlite::params![
                collection_id,
                input.media_id,
                input.media_type.to_lowercase(),
                input.source_id,
                input.title,
                input.subtitle,
                input.thumbnail_url,
                input.page_url,
                input.stream_hint,
                next_pos,
                now,
            ],
        )?;

        tx.execute(
            "UPDATE collections SET updated_at = ?1 WHERE collection_id = ?2",
            rusqlite::params![now, collection_id],
        )?;

        let actual_pos: i64 = tx.query_row(
            "SELECT position FROM collection_items WHERE collection_id = ?1 AND media_id = ?2",
            rusqlite::params![collection_id, input.media_id],
            |row| row.get(0),
        )?;
        tx.commit()?;
        Ok(actual_pos)
    })?;

    Ok(CollectionItemEntry {
        collection_id: collection_id.to_string(),
        media_id: input.media_id,
        media_type: input.media_type.to_lowercase(),
        source_id: input.source_id,
        title: input.title,
        subtitle: input.subtitle,
        thumbnail_url: input.thumbnail_url,
        page_url: input.page_url,
        stream_hint: input.stream_hint,
        position,
        added_at: now,
    })
}

/// Removes a single item from a collection.
pub fn remove_collection_item(
    db: &Database,
    collection_id: &str,
    media_id: &str,
) -> Result<(), CoreError> {
    let now = now_unix_secs();
    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "DELETE FROM collection_items WHERE collection_id = ?1 AND media_id = ?2",
            rusqlite::params![collection_id, media_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Item '{media_id}' not found in collection '{collection_id}'"),
            });
        }
        tx.execute(
            "UPDATE collections SET updated_at = ?1 WHERE collection_id = ?2",
            rusqlite::params![now, collection_id],
        )?;
        tx.commit()?;
        Ok(())
    })
}

/// Atomically reorders items inside a collection according to the given `media_ids` order.
pub fn reorder_collection_items(
    db: &Database,
    collection_id: &str,
    media_ids: &[String],
) -> Result<(), CoreError> {
    let _ = get_collection_summary(db, collection_id)?;
    let now = now_unix_secs();

    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        for (idx, media_id) in media_ids.iter().enumerate() {
            tx.execute(
                "UPDATE collection_items SET position = ?1 WHERE collection_id = ?2 AND media_id = ?3",
                rusqlite::params![idx as i64, collection_id, media_id],
            )?;
        }
        tx.execute(
            "UPDATE collections SET updated_at = ?1 WHERE collection_id = ?2",
            rusqlite::params![now, collection_id],
        )?;
        tx.commit()?;
        Ok(())
    })
}
