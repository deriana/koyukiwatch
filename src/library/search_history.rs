use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::models::SearchHistoryEntry;

/// Records a search query for the active profile.
pub fn record_search(
    db: &Database,
    query: &str,
    scope: Option<&str>,
) -> Result<SearchHistoryEntry, CoreError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Config {
            msg: "Search query cannot be empty".to_string(),
        });
    }
    let pid = active_profile_id(db);
    let scope_val = scope
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("all")
        .to_lowercase();
    let now = now_unix_secs();

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO search_history (profile_id, query, scope, searched_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(profile_id, query, scope) DO UPDATE SET searched_at = excluded.searched_at",
            rusqlite::params![pid, trimmed, scope_val, now],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM search_history WHERE profile_id = ?1 AND query = ?2 AND scope = ?3",
            rusqlite::params![pid, trimmed, scope_val],
            |row| row.get(0),
        )?;
        Ok(SearchHistoryEntry {
            id,
            query: trimmed.to_string(),
            scope: scope_val,
            searched_at: now,
        })
    })
}

/// Lists recent search queries for the active profile.
pub fn list_search_history(
    db: &Database,
    scope_filter: Option<&str>,
    limit: u32,
) -> Result<Vec<SearchHistoryEntry>, CoreError> {
    let pid = active_profile_id(db);
    let cap = if limit == 0 { 15 } else { limit.min(100) };
    db.with_conn(|conn| {
        let mut items = Vec::new();
        if let Some(sc) = scope_filter
            .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all"))
        {
            let mut stmt = conn.prepare(
                "SELECT id, query, scope, searched_at
                 FROM search_history
                 WHERE profile_id = ?1 AND scope = ?2
                 ORDER BY searched_at DESC, id DESC
                 LIMIT ?3",
            )?;
            let rows = stmt.query_map(
                rusqlite::params![pid, sc.to_lowercase(), cap],
                map_entry,
            )?;
            for item in rows {
                items.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, query, scope, searched_at
                 FROM search_history
                 WHERE profile_id = ?1
                 ORDER BY searched_at DESC, id DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(rusqlite::params![pid, cap], map_entry)?;
            for item in rows {
                items.push(item?);
            }
        }
        Ok(items)
    })
}

fn map_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<SearchHistoryEntry> {
    Ok(SearchHistoryEntry {
        id: row.get(0)?,
        query: row.get(1)?,
        scope: row.get(2)?,
        searched_at: row.get(3)?,
    })
}

/// Deletes a specific search query or clears search history for the active profile.
pub fn delete_search_history(
    db: &Database,
    query_filter: Option<&str>,
    scope_filter: Option<&str>,
) -> Result<(), CoreError> {
    let pid = active_profile_id(db);
    let q = query_filter.map(str::trim).filter(|s| !s.is_empty());
    let sc = scope_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .map(|s| s.to_lowercase());

    db.with_conn(|conn| {
        match (q, sc) {
            (Some(qv), Some(sv)) => {
                conn.execute(
                    "DELETE FROM search_history WHERE profile_id = ?1 AND query = ?2 AND scope = ?3",
                    rusqlite::params![pid, qv, sv],
                )?;
            }
            (Some(qv), None) => {
                conn.execute(
                    "DELETE FROM search_history WHERE profile_id = ?1 AND query = ?2",
                    rusqlite::params![pid, qv],
                )?;
            }
            (None, Some(sv)) => {
                conn.execute(
                    "DELETE FROM search_history WHERE profile_id = ?1 AND scope = ?2",
                    rusqlite::params![pid, sv],
                )?;
            }
            (None, None) => {
                conn.execute("DELETE FROM search_history WHERE profile_id = ?1", [&pid])?;
            }
        }
        Ok(())
    })
}
