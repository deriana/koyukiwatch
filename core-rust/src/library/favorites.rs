use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::models::{LibraryItem, UpsertLibraryItemInput};

/// Lists library items for the active profile with optional filters.
pub fn list_library(
    db: &Database,
    media_type_filter: Option<&str>,
    status_filter: Option<&str>,
    favorite_only: bool,
) -> Result<Vec<LibraryItem>, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT media_id, media_type, source_id, title, subtitle, thumbnail_url,
                    page_url, status, is_favorite, user_rating, notes, added_at, updated_at
             FROM library_items
             WHERE profile_id = ?1
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([&pid], map_library_item)?;
        let mt_want = media_type_filter
            .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all"))
            .map(|s| s.to_lowercase());
        let st_want = status_filter
            .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all"))
            .map(|s| s.to_lowercase());

        let mut items = Vec::new();
        for row in rows {
            let item = row?;
            if let Some(ref mt) = mt_want {
                if item.media_type.to_lowercase() != *mt {
                    continue;
                }
            }
            if let Some(ref st) = st_want {
                if item.status.to_lowercase() != *st {
                    continue;
                }
            }
            if favorite_only && !item.is_favorite {
                continue;
            }
            items.push(item);
        }
        Ok(items)
    })
}

fn map_library_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<LibraryItem> {
    let fav_int: i64 = row.get(8)?;
    Ok(LibraryItem {
        media_id: row.get(0)?,
        media_type: row.get(1)?,
        source_id: row.get(2)?,
        title: row.get(3)?,
        subtitle: row.get(4)?,
        thumbnail_url: row.get(5)?,
        page_url: row.get(6)?,
        status: row.get(7)?,
        is_favorite: fav_int != 0,
        user_rating: row.get(9)?,
        notes: row.get(10)?,
        added_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn get_library_item(db: &Database, media_id: &str) -> Result<LibraryItem, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT media_id, media_type, source_id, title, subtitle, thumbnail_url,
                    page_url, status, is_favorite, user_rating, notes, added_at, updated_at
             FROM library_items
             WHERE profile_id = ?1 AND media_id = ?2",
        )?;
        let mut rows = stmt.query(rusqlite::params![pid, media_id])?;
        if let Some(row) = rows.next()? {
            Ok(map_library_item(row)?)
        } else {
            Err(CoreError::NotFound {
                msg: format!("Library item '{media_id}' not found"),
            })
        }
    })
}

/// Inserts or updates a unified library item (status, favorite ❤️, rating 1.0–10.0, notes).
pub fn upsert_library_item(
    db: &Database,
    input: UpsertLibraryItemInput,
) -> Result<LibraryItem, CoreError> {
    if let Some(rating) = input.user_rating {
        if !(1.0..=10.0).contains(&rating) {
            return Err(CoreError::Config {
                msg: "user_rating must be between 1.0 and 10.0".to_string(),
            });
        }
    }

    let pid = active_profile_id(db);
    let now = now_unix_secs();
    let status = input
        .status
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "planned".to_string())
        .to_lowercase();
    let fav_int: i64 = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO library_items (
                profile_id, media_id, media_type, source_id, title, subtitle, thumbnail_url,
                page_url, status, is_favorite, user_rating, notes, added_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)
            ON CONFLICT(profile_id, media_id) DO UPDATE SET
                title = excluded.title,
                subtitle = COALESCE(excluded.subtitle, library_items.subtitle),
                thumbnail_url = COALESCE(excluded.thumbnail_url, library_items.thumbnail_url),
                page_url = excluded.page_url,
                status = excluded.status,
                is_favorite = COALESCE(?14, library_items.is_favorite),
                user_rating = COALESCE(excluded.user_rating, library_items.user_rating),
                notes = COALESCE(excluded.notes, library_items.notes),
                updated_at = excluded.updated_at",
            rusqlite::params![
                pid,
                input.media_id,
                input.media_type.to_lowercase(),
                input.source_id,
                input.title,
                input.subtitle,
                input.thumbnail_url,
                input.page_url,
                status,
                fav_int,
                input.user_rating,
                input.notes,
                now,
                input.is_favorite.map(|b| if b { 1i64 } else { 0i64 }),
            ],
        )?;
        Ok(())
    })?;

    get_library_item(db, &input.media_id)
}

/// Toggles the favorite flag ❤️ for an existing library item in the active profile.
pub fn toggle_favorite(
    db: &Database,
    media_id: &str,
    is_favorite: bool,
) -> Result<LibraryItem, CoreError> {
    let pid = active_profile_id(db);
    let now = now_unix_secs();
    let fav_int: i64 = if is_favorite { 1 } else { 0 };
    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE library_items SET is_favorite = ?1, updated_at = ?2 WHERE profile_id = ?3 AND media_id = ?4",
            rusqlite::params![fav_int, now, pid, media_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Library item '{media_id}' not found"),
            });
        }
        Ok(())
    })?;
    get_library_item(db, media_id)
}

/// Removes an item from the active profile's unified library.
pub fn remove_library_item(db: &Database, media_id: &str) -> Result<(), CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let changed = conn.execute(
            "DELETE FROM library_items WHERE profile_id = ?1 AND media_id = ?2",
            rusqlite::params![pid, media_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Library item '{media_id}' not found"),
            });
        }
        Ok(())
    })
}
