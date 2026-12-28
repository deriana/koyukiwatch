use uuid::Uuid;

use crate::config;
use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::ProfileInfo;

pub const DEFAULT_PROFILE_ID: &str = "default";
const ACTIVE_PROFILE_KEY: &str = "active_profile_id";

/// Returns the currently active `profile_id` (defaults to `"default"`).
pub fn active_profile_id(db: &Database) -> String {
    config::get_setting(db, ACTIVE_PROFILE_KEY)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_PROFILE_ID.to_string())
}

/// Lists all local profiles with `is_active` and `has_pin` flags (never exposes PIN hash).
pub fn list_profiles(db: &Database) -> Result<Vec<ProfileInfo>, CoreError> {
    let active = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT profile_id, name, avatar_color, pin_hash, is_kids, created_at, updated_at
             FROM profiles
             ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let pid: String = row.get(0)?;
            let pin_hash: Option<String> = row.get(3)?;
            let is_kids_int: i64 = row.get(4)?;
            Ok(ProfileInfo {
                is_active: pid == active,
                profile_id: pid,
                name: row.get(1)?,
                avatar_color: row.get(2)?,
                has_pin: pin_hash.as_deref().map(|s| !s.is_empty()).unwrap_or(false),
                is_kids: is_kids_int != 0,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        let mut profiles = Vec::new();
        for p in rows {
            profiles.push(p?);
        }
        Ok(profiles)
    })
}

/// Returns the currently active profile's details.
pub fn get_active_profile(db: &Database) -> Result<ProfileInfo, CoreError> {
    let active = active_profile_id(db);
    get_profile(db, &active)
}

fn get_profile(db: &Database, profile_id: &str) -> Result<ProfileInfo, CoreError> {
    let active = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT profile_id, name, avatar_color, pin_hash, is_kids, created_at, updated_at
             FROM profiles
             WHERE profile_id = ?1",
        )?;
        let mut rows = stmt.query([profile_id])?;
        if let Some(row) = rows.next()? {
            let pid: String = row.get(0)?;
            let pin_hash: Option<String> = row.get(3)?;
            let is_kids_int: i64 = row.get(4)?;
            Ok(ProfileInfo {
                is_active: pid == active,
                profile_id: pid,
                name: row.get(1)?,
                avatar_color: row.get(2)?,
                has_pin: pin_hash.as_deref().map(|s| !s.is_empty()).unwrap_or(false),
                is_kids: is_kids_int != 0,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        } else {
            Err(CoreError::NotFound {
                msg: format!("Profile '{profile_id}' not found"),
            })
        }
    })
}

/// Creates a new local profile with optional color, PIN, and kids flag.
pub fn create_profile(
    db: &Database,
    name: &str,
    avatar_color: Option<String>,
    pin: Option<String>,
    is_kids: bool,
) -> Result<ProfileInfo, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Config {
            msg: "Profile name cannot be empty".to_string(),
        });
    }
    let profile_id = Uuid::new_v4().to_string();
    let pin_hash = pin
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| hash_pin(&profile_id, p));
    let now = now_unix_secs();

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO profiles (profile_id, name, avatar_color, pin_hash, is_kids, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            rusqlite::params![
                profile_id,
                trimmed,
                avatar_color,
                pin_hash,
                if is_kids { 1i64 } else { 0i64 },
                now,
            ],
        )?;
        Ok(())
    })?;

    get_profile(db, &profile_id)
}

/// Updates an existing profile's name, avatar color, PIN (empty string clears PIN), or kids flag.
pub fn update_profile(
    db: &Database,
    profile_id: &str,
    name: Option<String>,
    avatar_color: Option<String>,
    pin: Option<String>,
    is_kids: Option<bool>,
) -> Result<ProfileInfo, CoreError> {
    if let Some(ref n) = name {
        if n.trim().is_empty() {
            return Err(CoreError::Config {
                msg: "Profile name cannot be empty".to_string(),
            });
        }
    }
    let now = now_unix_secs();
    let update_pin = pin.is_some();
    let new_pin_hash = pin.and_then(|p| {
        let t = p.trim();
        if t.is_empty() {
            None
        } else {
            Some(hash_pin(profile_id, t))
        }
    });

    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE profiles SET
                name = COALESCE(?1, name),
                avatar_color = COALESCE(?2, avatar_color),
                pin_hash = CASE WHEN ?3 = 1 THEN ?4 ELSE pin_hash END,
                is_kids = COALESCE(?5, is_kids),
                updated_at = ?6
             WHERE profile_id = ?7",
            rusqlite::params![
                name.map(|n| n.trim().to_string()),
                avatar_color,
                if update_pin { 1i64 } else { 0i64 },
                new_pin_hash,
                is_kids.map(|b| if b { 1i64 } else { 0i64 }),
                now,
                profile_id,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Profile '{profile_id}' not found"),
            });
        }
        Ok(())
    })?;

    get_profile(db, profile_id)
}

/// Switches the active profile after verifying PIN (when profile has a PIN set).
pub fn switch_profile(
    db: &Database,
    profile_id: &str,
    pin: Option<&str>,
) -> Result<ProfileInfo, CoreError> {
    let stored_hash: Option<String> = db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT pin_hash FROM profiles WHERE profile_id = ?1")?;
        let mut rows = stmt.query([profile_id])?;
        if let Some(row) = rows.next()? {
            Ok(row.get(0)?)
        } else {
            Err(CoreError::NotFound {
                msg: format!("Profile '{profile_id}' not found"),
            })
        }
    })?;

    if let Some(expected_hash) = stored_hash.filter(|h| !h.is_empty()) {
        let provided = pin.map(str::trim).unwrap_or("");
        if provided.is_empty() || hash_pin(profile_id, provided) != expected_hash {
            return Err(CoreError::Config {
                msg: "Invalid profile PIN".to_string(),
            });
        }
    }

    config::set_setting(db, ACTIVE_PROFILE_KEY, Some(profile_id.to_string()))?;
    get_profile(db, profile_id)
}

/// Deletes a non-default profile and all of its isolated local data.
pub fn delete_profile(db: &Database, profile_id: &str) -> Result<(), CoreError> {
    if profile_id == DEFAULT_PROFILE_ID {
        return Err(CoreError::Config {
            msg: "Cannot delete the default profile".to_string(),
        });
    }

    let was_active = active_profile_id(db) == profile_id;
    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        let changed = tx.execute("DELETE FROM profiles WHERE profile_id = ?1", [profile_id])?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Profile '{profile_id}' not found"),
            });
        }
        tx.execute("DELETE FROM collections WHERE profile_id = ?1", [profile_id])?;
        tx.execute(
            "DELETE FROM library_items WHERE profile_id = ?1",
            [profile_id],
        )?;
        tx.execute(
            "DELETE FROM watch_history WHERE profile_id = ?1",
            [profile_id],
        )?;
        tx.execute("DELETE FROM play_queue WHERE profile_id = ?1", [profile_id])?;
        tx.execute(
            "DELETE FROM search_history WHERE profile_id = ?1",
            [profile_id],
        )?;
        tx.execute(
            "DELETE FROM local_folders WHERE profile_id = ?1",
            [profile_id],
        )?;
        tx.execute(
            "DELETE FROM local_media WHERE profile_id = ?1",
            [profile_id],
        )?;
        tx.commit()?;
        Ok(())
    })?;

    if was_active {
        let _ = config::set_setting(db, ACTIVE_PROFILE_KEY, Some(DEFAULT_PROFILE_ID.to_string()));
    }
    Ok(())
}

/// Salted deterministic 128-bit FNV-style PIN hash (no external crypto dependency needed for local TV PIN).
fn hash_pin(profile_id: &str, pin: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for byte in b"core_rust_pin_v1:"
        .iter()
        .chain(profile_id.as_bytes())
        .chain(b":")
        .chain(pin.as_bytes())
    {
        h1 ^= *byte as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= (*byte as u64).wrapping_mul(31);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!("{h1:016x}{h2:016x}")
}
