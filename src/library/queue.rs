use uuid::Uuid;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::models::{QueueItem, QueueItemInput};

/// Lists all items currently in the active profile's playback queue ordered by `position ASC`.
pub fn list_queue(db: &Database) -> Result<Vec<QueueItem>, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT queue_id, media_id, episode_id, media_type, source_id, title, subtitle,
                    thumbnail_url, page_url, stream_hint, position, added_at
             FROM play_queue
             WHERE profile_id = ?1
             ORDER BY position ASC, added_at ASC",
        )?;
        let rows = stmt.query_map([&pid], |row| {
            Ok(QueueItem {
                queue_id: row.get(0)?,
                media_id: row.get(1)?,
                episode_id: row.get(2)?,
                media_type: row.get(3)?,
                source_id: row.get(4)?,
                title: row.get(5)?,
                subtitle: row.get(6)?,
                thumbnail_url: row.get(7)?,
                page_url: row.get(8)?,
                stream_hint: row.get(9)?,
                position: row.get(10)?,
                added_at: row.get(11)?,
            })
        })?;
        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    })
}

/// Enqueues items for the active profile using `mode`: `"append"`, `"play_next"`, or `"replace"`.
pub fn enqueue_items(
    db: &Database,
    inputs: Vec<QueueItemInput>,
    mode: &str,
) -> Result<Vec<QueueItem>, CoreError> {
    let pid = active_profile_id(db);
    let now = now_unix_secs();
    let mode_lc = mode.trim().to_lowercase();

    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        let start_pos: i64 = match mode_lc.as_str() {
            "replace" => {
                tx.execute("DELETE FROM play_queue WHERE profile_id = ?1", [&pid])?;
                0
            }
            "play_next" => {
                let shift = inputs.len() as i64;
                if shift > 0 {
                    tx.execute(
                        "UPDATE play_queue SET position = position + ?1 WHERE profile_id = ?2",
                        rusqlite::params![shift, pid],
                    )?;
                }
                0
            }
            _ => tx.query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM play_queue WHERE profile_id = ?1",
                [&pid],
                |row| row.get(0),
            )?,
        };

        for (idx, item) in inputs.into_iter().enumerate() {
            let queue_id = Uuid::new_v4().to_string();
            let pos = start_pos + idx as i64;
            tx.execute(
                "INSERT INTO play_queue (
                    queue_id, profile_id, media_id, episode_id, media_type, source_id, title, subtitle,
                    thumbnail_url, page_url, stream_hint, position, added_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                rusqlite::params![
                    queue_id,
                    pid,
                    item.media_id,
                    item.episode_id.unwrap_or_default(),
                    item.media_type.to_lowercase(),
                    item.source_id,
                    item.title,
                    item.subtitle,
                    item.thumbnail_url,
                    item.page_url,
                    item.stream_hint,
                    pos,
                    now,
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    })?;

    list_queue(db)
}

/// Removes a single item from the active profile's playback queue.
pub fn remove_queue_item(db: &Database, queue_id: &str) -> Result<(), CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let changed = conn.execute(
            "DELETE FROM play_queue WHERE profile_id = ?1 AND queue_id = ?2",
            rusqlite::params![pid, queue_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Queue item '{queue_id}' not found"),
            });
        }
        Ok(())
    })
}

/// Clears all items from the active profile's playback queue.
pub fn clear_queue(db: &Database) -> Result<(), CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        conn.execute("DELETE FROM play_queue WHERE profile_id = ?1", [&pid])?;
        Ok(())
    })
}
