use std::path::{Path, PathBuf};

use regex::Regex;
use uuid::Uuid;

use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::library::profiles::active_profile_id;
use crate::metadata;
use crate::models::{
    LocalMediaFolder, LocalMediaItem, LocalScanSummary, UpdateLocalMediaInput,
};
use crate::music;

const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "webm", "avi", "mov", "m4v"];
const AUDIO_EXTS: &[&str] = &["mp3", "flac", "m4a", "wav", "ogg", "opus", "aac"];

/// Registers a local directory for auto-detect scanning.
pub fn add_local_folder(
    db: &Database,
    path: &str,
    media_type: Option<&str>,
    recursive: bool,
) -> Result<LocalMediaFolder, CoreError> {
    let trimmed = path.trim();
    let dir = Path::new(trimmed);
    if !dir.is_dir() {
        return Err(CoreError::NotFound {
            msg: format!("Local folder not found: '{trimmed}'"),
        });
    }
    let canonical = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.to_path_buf())
        .to_string_lossy()
        .to_string();
    let pid = active_profile_id(db);
    let mt = media_type
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("auto")
        .to_lowercase();
    let folder_id = Uuid::new_v4().to_string();

    let saved_id = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO local_folders (folder_id, profile_id, path, media_type, recursive)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(profile_id, path) DO UPDATE SET
                media_type = excluded.media_type,
                recursive = excluded.recursive",
            rusqlite::params![
                folder_id,
                pid,
                canonical,
                mt,
                if recursive { 1i64 } else { 0i64 },
            ],
        )?;
        let actual_id: String = conn.query_row(
            "SELECT folder_id FROM local_folders WHERE profile_id = ?1 AND path = ?2",
            rusqlite::params![pid, canonical],
            |row| row.get(0),
        )?;
        Ok(actual_id)
    })?;

    get_local_folder(db, &saved_id)
}

/// Lists registered local folders for the active profile.
pub fn list_local_folders(db: &Database) -> Result<Vec<LocalMediaFolder>, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT folder_id, path, media_type, recursive, last_scanned_at
             FROM local_folders
             WHERE profile_id = ?1
             ORDER BY path ASC",
        )?;
        let rows = stmt.query_map([&pid], |row| {
            let rec: i64 = row.get(3)?;
            Ok(LocalMediaFolder {
                folder_id: row.get(0)?,
                path: row.get(1)?,
                media_type: row.get(2)?,
                recursive: rec != 0,
                last_scanned_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    })
}

fn get_local_folder(db: &Database, folder_id: &str) -> Result<LocalMediaFolder, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT folder_id, path, media_type, recursive, last_scanned_at
             FROM local_folders
             WHERE profile_id = ?1 AND folder_id = ?2",
        )?;
        let mut rows = stmt.query(rusqlite::params![pid, folder_id])?;
        if let Some(row) = rows.next()? {
            let rec: i64 = row.get(3)?;
            Ok(LocalMediaFolder {
                folder_id: row.get(0)?,
                path: row.get(1)?,
                media_type: row.get(2)?,
                recursive: rec != 0,
                last_scanned_at: row.get(4)?,
            })
        } else {
            Err(CoreError::NotFound {
                msg: format!("Local folder '{folder_id}' not found"),
            })
        }
    })
}

/// Removes a registered local folder (does NOT delete physical files on disk).
pub fn remove_local_folder(db: &Database, folder_id: &str) -> Result<(), CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let changed = conn.execute(
            "DELETE FROM local_folders WHERE profile_id = ?1 AND folder_id = ?2",
            rusqlite::params![pid, folder_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Local folder '{folder_id}' not found"),
            });
        }
        Ok(())
    })
}

/// Scans a registered local folder for supported video/audio files + companion `.srt`/`.vtt` subtitles,
/// and optionally auto-searches metadata from TMDB/TVMaze/IMDb/AniList/Deezer.
pub async fn scan_local_folder(
    db: &Database,
    client: &reqwest::Client,
    folder_id: &str,
    auto_match: bool,
    prune_missing: bool,
) -> Result<LocalScanSummary, CoreError> {
    let folder = get_local_folder(db, folder_id)?;
    let root = PathBuf::from(&folder.path);
    if !root.is_dir() {
        return Err(CoreError::NotFound {
            msg: format!("Folder no longer exists: '{}'", folder.path),
        });
    }

    let mut discovered = Vec::new();
    collect_media_files(&root, folder.recursive, &mut discovered);

    let mut added_or_updated = 0i64;
    let mut matched_metadata = 0i64;
    for path in &discovered {
        let path_str = path.to_string_lossy().to_string();
        let hint_type = if folder.media_type == "auto" {
            None
        } else {
            Some(folder.media_type.as_str())
        };
        if let Ok(item) = import_local_file(db, client, &path_str, hint_type, auto_match).await {
            added_or_updated += 1;
            if item.metadata_provider.is_some() {
                matched_metadata += 1;
            }
        }
    }

    let mut pruned_missing = 0i64;
    if prune_missing {
        let pid = active_profile_id(db);
        let prefix = folder.path.clone();
        let existing = list_local_media(db, None, None)?;
        for item in existing {
            if item.file_path.starts_with(&prefix) && !Path::new(&item.file_path).is_file() {
                let _ = db.with_conn(|conn| {
                    conn.execute(
                        "DELETE FROM local_media WHERE profile_id = ?1 AND local_id = ?2",
                        rusqlite::params![pid, item.local_id],
                    )?;
                    Ok(())
                });
                pruned_missing += 1;
            }
        }
    }

    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE local_folders SET last_scanned_at = ?1 WHERE folder_id = ?2",
            rusqlite::params![now, folder_id],
        )?;
        Ok(())
    })?;

    Ok(LocalScanSummary {
        folder_id: folder_id.to_string(),
        scanned_files: discovered.len() as i64,
        added_or_updated,
        matched_metadata,
        pruned_missing,
    })
}

/// Imports a single local video/audio file, parses its filename, detects companion `.srt`/`.vtt` subtitles,
/// and optionally auto-searches metadata.
pub async fn import_local_file(
    db: &Database,
    client: &reqwest::Client,
    file_path: &str,
    media_type_hint: Option<&str>,
    auto_match: bool,
) -> Result<LocalMediaItem, CoreError> {
    let path = Path::new(file_path.trim());
    if !path.is_file() {
        return Err(CoreError::NotFound {
            msg: format!("Local file not found: '{file_path}'"),
        });
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let is_video = VIDEO_EXTS.contains(&ext.as_str());
    let is_audio = AUDIO_EXTS.contains(&ext.as_str());
    if !is_video && !is_audio {
        return Err(CoreError::Config {
            msg: format!("Unsupported local media extension '.{ext}'"),
        });
    }

    let canonical_path = path
        .canonicalize()
        .unwrap_or_else(|_| path.to_path_buf());
    let canonical_str = canonical_path.to_string_lossy().to_string();
    let file_name = canonical_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let file_size_bytes = std::fs::metadata(&canonical_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);

    let parsed = parse_local_filename(&file_name, is_audio);
    let resolved_type = media_type_hint
        .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("auto"))
        .map(|s| s.to_lowercase())
        .unwrap_or(parsed.inferred_type);

    let subtitle_path = if is_video {
        find_companion_subtitle(&canonical_path)
    } else {
        None
    };

    let pid = active_profile_id(db);
    let now = now_unix_secs();
    let new_id = Uuid::new_v4().to_string();

    let local_id = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO local_media (
                local_id, profile_id, file_path, file_name, file_size_bytes, extension,
                media_type, title, clean_title, artist, episode_label, release_year,
                subtitle_path, added_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)
            ON CONFLICT(profile_id, file_path) DO UPDATE SET
                file_size_bytes = excluded.file_size_bytes,
                subtitle_path = COALESCE(excluded.subtitle_path, local_media.subtitle_path),
                updated_at = excluded.updated_at",
            rusqlite::params![
                new_id,
                pid,
                canonical_str,
                file_name,
                file_size_bytes,
                ext,
                resolved_type,
                parsed.title,
                parsed.clean_title,
                parsed.artist,
                parsed.episode_label,
                parsed.release_year,
                subtitle_path,
                now,
            ],
        )?;
        let actual_id: String = conn.query_row(
            "SELECT local_id FROM local_media WHERE profile_id = ?1 AND file_path = ?2",
            rusqlite::params![pid, canonical_str],
            |row| row.get(0),
        )?;
        Ok(actual_id)
    })?;

    if auto_match {
        if let Ok(matched) = auto_match_local_media(db, client, &local_id, None, None).await {
            return Ok(matched);
        }
    }

    get_local_media(db, &local_id)
}

/// Auto-searches external metadata (TMDB / TVMaze / IMDb / AniList / Deezer+LRCLIB) for a local file.
pub async fn auto_match_local_media(
    db: &Database,
    client: &reqwest::Client,
    local_id: &str,
    custom_query: Option<&str>,
    custom_media_type: Option<&str>,
) -> Result<LocalMediaItem, CoreError> {
    let item = get_local_media(db, local_id)?;
    let media_type = custom_media_type
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| item.media_type.clone());
    let query = custom_query
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&item.clean_title);

    let pid = active_profile_id(db);
    let now = now_unix_secs();

    if media_type == "music" {
        let artist_query = item.artist.as_deref().unwrap_or(query);
        let artist_res = music::get_artist_info(client, artist_query).await.ok();
        let lyrics_res = music::get_lyrics(db, client, query, item.artist.as_deref(), None)
            .await
            .ok();

        let title = lyrics_res
            .as_ref()
            .map(|l| l.track_name.clone())
            .unwrap_or_else(|| item.title.clone());
        let artist = lyrics_res
            .as_ref()
            .map(|l| l.artist_name.clone())
            .or_else(|| artist_res.as_ref().map(|a| a.name.clone()))
            .or(item.artist.clone());
        let album = lyrics_res
            .as_ref()
            .and_then(|l| l.album_name.clone())
            .or(item.album.clone());
        let poster_url = artist_res
            .as_ref()
            .and_then(|a| a.picture_url.clone())
            .or(item.poster_url.clone());
        let overview = artist_res
            .as_ref()
            .and_then(|a| a.bio.clone())
            .or(item.overview.clone());
        let external_id = artist_res.as_ref().map(|a| a.artist_id.clone());

        db.with_conn(|conn| {
            conn.execute(
                "UPDATE local_media SET
                    media_type = 'music',
                    title = ?1,
                    artist = ?2,
                    album = ?3,
                    poster_url = ?4,
                    overview = ?5,
                    external_id = COALESCE(?6, external_id),
                    metadata_provider = 'deezer_lrclib',
                    updated_at = ?7
                 WHERE profile_id = ?8 AND local_id = ?9",
                rusqlite::params![
                    title,
                    artist,
                    album,
                    poster_url,
                    overview,
                    external_id,
                    now,
                    pid,
                    local_id,
                ],
            )?;
            Ok(())
        })?;
    } else {
        let meta = metadata::fetch_metadata(db, client, query, &media_type).await?;
        db.with_conn(|conn| {
            conn.execute(
                "UPDATE local_media SET
                    media_type = ?1,
                    title = ?2,
                    clean_title = ?3,
                    overview = COALESCE(?4, overview),
                    poster_url = COALESCE(?5, poster_url),
                    backdrop_url = COALESCE(?6, backdrop_url),
                    rating = COALESCE(?7, rating),
                    release_year = COALESCE(?8, release_year),
                    external_id = COALESCE(?9, external_id),
                    metadata_provider = ?10,
                    updated_at = ?11
                 WHERE profile_id = ?12 AND local_id = ?13",
                rusqlite::params![
                    media_type,
                    meta.clean_title,
                    meta.clean_title,
                    meta.overview,
                    meta.poster_url,
                    meta.backdrop_url,
                    meta.rating,
                    meta.release_year,
                    meta.external_id,
                    meta.provider,
                    now,
                    pid,
                    local_id,
                ],
            )?;
            Ok(())
        })?;
    }

    get_local_media(db, local_id)
}

/// Lists all local media items for the active profile, optionally filtered by `media_type` and text `query`.
pub fn list_local_media(
    db: &Database,
    media_type_filter: Option<&str>,
    query_filter: Option<&str>,
) -> Result<Vec<LocalMediaItem>, CoreError> {
    let pid = active_profile_id(db);
    let mt_want = media_type_filter
        .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all"))
        .map(|s| s.to_lowercase());
    let q_want = query_filter
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());

    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT local_id, file_path, file_name, file_size_bytes, extension, media_type,
                    title, clean_title, artist, album, episode_label, overview, poster_url,
                    backdrop_url, rating, release_year, external_id, metadata_provider,
                    subtitle_path, added_at, updated_at
             FROM local_media
             WHERE profile_id = ?1
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([&pid], map_local_media)?;
        let mut items = Vec::new();
        for r in rows {
            let item = r?;
            if let Some(ref mt) = mt_want {
                if item.media_type.to_lowercase() != *mt {
                    continue;
                }
            }
            if let Some(ref q) = q_want {
                let hay = format!(
                    "{} {} {} {}",
                    item.title,
                    item.file_name,
                    item.artist.as_deref().unwrap_or(""),
                    item.album.as_deref().unwrap_or("")
                )
                .to_lowercase();
                if !hay.contains(q) {
                    continue;
                }
            }
            items.push(item);
        }
        Ok(items)
    })
}

/// Gets a single local media item by ID for the active profile.
pub fn get_local_media(db: &Database, local_id: &str) -> Result<LocalMediaItem, CoreError> {
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT local_id, file_path, file_name, file_size_bytes, extension, media_type,
                    title, clean_title, artist, album, episode_label, overview, poster_url,
                    backdrop_url, rating, release_year, external_id, metadata_provider,
                    subtitle_path, added_at, updated_at
             FROM local_media
             WHERE profile_id = ?1 AND local_id = ?2",
        )?;
        let mut rows = stmt.query(rusqlite::params![pid, local_id])?;
        if let Some(row) = rows.next()? {
            Ok(map_local_media(row)?)
        } else {
            Err(CoreError::NotFound {
                msg: format!("Local media '{local_id}' not found"),
            })
        }
    })
}

/// Manually edits metadata fields of a local media item (title, category, poster, overview, etc.).
pub fn update_local_media(
    db: &Database,
    local_id: &str,
    input: UpdateLocalMediaInput,
) -> Result<LocalMediaItem, CoreError> {
    let pid = active_profile_id(db);
    let now = now_unix_secs();
    let clean_title_update = input.title.as_deref().map(metadata::sanitize_title);

    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE local_media SET
                title = COALESCE(?1, title),
                clean_title = COALESCE(?2, clean_title),
                media_type = COALESCE(?3, media_type),
                artist = COALESCE(?4, artist),
                album = COALESCE(?5, album),
                episode_label = COALESCE(?6, episode_label),
                overview = COALESCE(?7, overview),
                poster_url = COALESCE(?8, poster_url),
                release_year = COALESCE(?9, release_year),
                subtitle_path = COALESCE(?10, subtitle_path),
                metadata_provider = 'manual',
                updated_at = ?11
             WHERE profile_id = ?12 AND local_id = ?13",
            rusqlite::params![
                input.title,
                clean_title_update,
                input.media_type.map(|s| s.to_lowercase()),
                input.artist,
                input.album,
                input.episode_label,
                input.overview,
                input.poster_url,
                input.release_year,
                input.subtitle_path,
                now,
                pid,
                local_id,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                msg: format!("Local media '{local_id}' not found"),
            });
        }
        Ok(())
    })?;

    get_local_media(db, local_id)
}

/// Removes a local media item from the DB, optionally deleting the physical file from disk.
pub fn delete_local_media(
    db: &Database,
    local_id: &str,
    delete_file_from_disk: bool,
) -> Result<(), CoreError> {
    let item = get_local_media(db, local_id)?;
    if delete_file_from_disk {
        if let Err(e) = std::fs::remove_file(&item.file_path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(CoreError::from(e));
            }
        }
    }
    let pid = active_profile_id(db);
    db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM local_media WHERE profile_id = ?1 AND local_id = ?2",
            rusqlite::params![pid, local_id],
        )?;
        Ok(())
    })
}

fn map_local_media(row: &rusqlite::Row<'_>) -> rusqlite::Result<LocalMediaItem> {
    Ok(LocalMediaItem {
        local_id: row.get(0)?,
        file_path: row.get(1)?,
        file_name: row.get(2)?,
        file_size_bytes: row.get(3)?,
        extension: row.get(4)?,
        media_type: row.get(5)?,
        title: row.get(6)?,
        clean_title: row.get(7)?,
        artist: row.get(8)?,
        album: row.get(9)?,
        episode_label: row.get(10)?,
        overview: row.get(11)?,
        poster_url: row.get(12)?,
        backdrop_url: row.get(13)?,
        rating: row.get(14)?,
        release_year: row.get(15)?,
        external_id: row.get(16)?,
        metadata_provider: row.get(17)?,
        subtitle_path: row.get(18)?,
        added_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

fn collect_media_files(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                collect_media_files(&path, true, out);
            }
        } else if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let lc = ext.to_lowercase();
                if VIDEO_EXTS.contains(&lc.as_str()) || AUDIO_EXTS.contains(&lc.as_str()) {
                    out.push(path);
                }
            }
        }
    }
}

fn find_companion_subtitle(video_path: &Path) -> Option<String> {
    let stem = video_path.file_stem()?.to_str()?;
    let parent = video_path.parent()?;
    for suffix in [".srt", ".vtt", ".id.srt", ".id.vtt", ".en.srt", ".en.vtt"] {
        let candidate = parent.join(format!("{stem}{suffix}"));
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    None
}

pub(crate) struct ParsedFilename {
    pub inferred_type: String,
    pub title: String,
    pub clean_title: String,
    pub artist: Option<String>,
    pub episode_label: Option<String>,
    pub release_year: Option<i32>,
}

/// Parses messy local filenames like `Inception.2010.1080p.BluRay.mp4`, `Frieren.S02E10.Sub.Indo.mkv`,
/// `[SubsPlease] Sousou no Frieren - 01 (1080p).mkv`, or `YOASOBI - Idol.mp3` into clean metadata hints.
pub(crate) fn parse_local_filename(file_name: &str, is_audio: bool) -> ParsedFilename {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);

    if is_audio {
        let normalized = stem.replace('_', " ");
        if let Some((artist_raw, track_raw)) = normalized.split_once(" - ") {
            let artist = artist_raw.trim().to_string();
            let track = track_raw.trim().to_string();
            return ParsedFilename {
                inferred_type: "music".to_string(),
                title: track.clone(),
                clean_title: metadata::sanitize_title(&track),
                artist: Some(artist),
                episode_label: None,
                release_year: None,
            };
        }
        let clean = metadata::sanitize_title(&normalized);
        return ParsedFilename {
            inferred_type: "music".to_string(),
            title: clean.clone(),
            clean_title: clean,
            artist: None,
            episode_label: None,
            release_year: None,
        };
    }

    let has_fansub_tag = stem.trim_start().starts_with('[');
    let spaced = stem.replace(['.', '_'], " ");

    // Detect S01E05, Episode 10, or fansub " - 01"
    let mut episode_cut_pos: Option<usize> = None;
    let episode_label = Regex::new(r"(?i)\b(S\d{1,2}E\d{1,3}|(?:Episode|Eps?|Ep)\s*\d{1,4})\b")
        .ok()
        .and_then(|re| {
            re.find(&spaced).map(|m| {
                episode_cut_pos = Some(m.start());
                m.as_str().to_string()
            })
        })
        .or_else(|| {
            Regex::new(r"\s-\s(\d{1,3})\b").ok().and_then(|re| {
                re.captures(&spaced).and_then(|caps| {
                    let full = caps.get(0)?;
                    let num = caps.get(1)?.as_str();
                    episode_cut_pos = Some(full.start());
                    Some(format!("Episode {num}"))
                })
            })
        });

    // Detect 4-digit release year (1920..=2035)
    let release_year = Regex::new(r"\b(19\d{2}|20[0-3]\d)\b")
        .ok()
        .and_then(|re| re.find(&spaced))
        .and_then(|m| m.as_str().parse::<i32>().ok());

    let mut base_title = spaced.clone();
    if let Some(pos) = episode_cut_pos {
        base_title.truncate(pos);
    }
    if let Some(yr) = release_year {
        let yr_str = yr.to_string();
        if let Some(pos) = base_title.find(&yr_str) {
            base_title.truncate(pos);
        }
    }

    let clean_title = metadata::sanitize_title(&base_title);
    let final_title = if clean_title.is_empty() {
        metadata::sanitize_title(&spaced)
    } else {
        clean_title.clone()
    };

    let inferred_type = if episode_label.is_some() {
        let lc = spaced.to_lowercase();
        if has_fansub_tag
            || lc.contains("sub indo")
            || lc.contains("otakudesu")
            || lc.contains("kusonime")
        {
            "anime"
        } else {
            "series"
        }
    } else if has_fansub_tag {
        "anime"
    } else {
        "movie"
    };

    ParsedFilename {
        inferred_type: inferred_type.to_string(),
        title: final_title.clone(),
        clean_title: final_title,
        artist: None,
        episode_label,
        release_year,
    }
}
