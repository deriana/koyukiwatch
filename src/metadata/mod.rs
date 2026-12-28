pub mod anime;
pub mod free_movie;
pub mod tmdb;

use regex::Regex;

use crate::config;
use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::MetadataDetail;

const CACHE_TTL_SECS: i64 = 7 * 24 * 60 * 60;

/// Strips bracketed tags, resolutions, release tags, and episode markers from a scraped title.
pub fn sanitize_title(raw_title: &str) -> String {
    let mut cleaned = raw_title.to_string();

    if let Ok(re_brackets) = Regex::new(r"\[[^\]]*\]|\([^)]*\)") {
        cleaned = re_brackets.replace_all(&cleaned, " ").into_owned();
    }

    if let Ok(re_junk) = Regex::new(
        r"(?i)\b(?:1080p|720p|480p|360p|sub\s*indo|subtitle\s+indonesia|batch|bd|web-?dl|bluray|hdtv|x264|x265|hevc|(?:episode|eps?|ep)\s*\d+)\b",
    ) {
        cleaned = re_junk.replace_all(&cleaned, " ").into_owned();
    }

    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Fetches metadata using cache-first policy (7-day TTL) and stale-cache fallback on network error.
pub async fn fetch_metadata(
    db: &Database,
    client: &reqwest::Client,
    raw_title: &str,
    category: &str,
) -> Result<MetadataDetail, CoreError> {
    let clean_title = sanitize_title(raw_title);
    let normalized_cat = category.trim().to_lowercase();
    let cache_key = format!("{normalized_cat}:{}", clean_title.to_lowercase());
    let now = now_unix_secs();

    let cached = get_cached_row(db, &cache_key)?;
    if let Some((detail, expires_at)) = &cached {
        if *expires_at > now {
            return Ok(detail.clone());
        }
    }

    let api_res = if normalized_cat == "anime" {
        anime::fetch_anime_metadata(client, &clean_title, &cache_key).await
    } else {
        let tmdb_key = config::get_setting(db, "tmdb_api_key")?
            .filter(|k| !k.trim().is_empty());

        if let Some(api_key) = tmdb_key {
            match tmdb::fetch_tmdb_metadata(client, &api_key, &clean_title, &normalized_cat, &cache_key).await {
                Ok(res) => Ok(res),
                Err(_) => {
                    free_movie::fetch_free_movie_or_series_metadata(
                        client,
                        &clean_title,
                        &normalized_cat,
                        &cache_key,
                    )
                    .await
                }
            }
        } else {
            // Zero-API-key automatic fallback: TVMaze (series + cast/photos) & IMDb public suggestion CDN (movies)
            free_movie::fetch_free_movie_or_series_metadata(
                client,
                &clean_title,
                &normalized_cat,
                &cache_key,
            )
            .await
        }
    };

    match api_res {
        Ok((detail, _raw_api_json)) => {
            let serialized = serde_json::to_string(&detail).unwrap_or_else(|_| "{}".to_string());
            save_cache_row(db, &detail, &serialized, now + CACHE_TTL_SECS)?;
            Ok(detail)
        }
        Err(err) => {
            if let Some((stale_detail, _)) = cached {
                Ok(stale_detail)
            } else {
                Err(err)
            }
        }
    }
}

pub fn get_cached_row(
    db: &Database,
    cache_key: &str,
) -> Result<Option<(MetadataDetail, i64)>, CoreError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT cache_key, provider, external_id, clean_title, overview,
                    poster_url, rating, release_year, raw_json, expires_at
             FROM metadata_cache
             WHERE cache_key = ?1",
        )?;
        let mut rows = stmt.query([cache_key])?;
        if let Some(row) = rows.next()? {
            let raw_json: Option<String> = row.get(8)?;
            let expires_at: i64 = row.get(9)?;

            if let Some(ref json_str) = raw_json {
                if let Ok(full_detail) = serde_json::from_str::<MetadataDetail>(json_str) {
                    return Ok(Some((full_detail, expires_at)));
                }
            }

            let detail = MetadataDetail {
                cache_key: row.get(0)?,
                provider: row.get(1)?,
                external_id: row.get(2)?,
                clean_title: row.get(3)?,
                overview: row.get(4)?,
                poster_url: row.get(5)?,
                backdrop_url: None,
                rating: row.get(6)?,
                release_year: row.get(7)?,
                genres: Vec::new(),
                studios: Vec::new(),
                trailer_youtube_id: None,
                credits: Vec::new(),
            };
            Ok(Some((detail, expires_at)))
        } else {
            Ok(None)
        }
    })
}

pub fn save_cache_row(
    db: &Database,
    detail: &MetadataDetail,
    raw_json: &str,
    expires_at: i64,
) -> Result<(), CoreError> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO metadata_cache (
                cache_key, provider, external_id, clean_title, overview,
                poster_url, rating, release_year, raw_json, expires_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(cache_key) DO UPDATE SET
                provider = excluded.provider,
                external_id = excluded.external_id,
                clean_title = excluded.clean_title,
                overview = excluded.overview,
                poster_url = excluded.poster_url,
                rating = excluded.rating,
                release_year = excluded.release_year,
                raw_json = excluded.raw_json,
                expires_at = excluded.expires_at",
            rusqlite::params![
                detail.cache_key,
                detail.provider,
                detail.external_id,
                detail.clean_title,
                detail.overview,
                detail.poster_url,
                detail.rating,
                detail.release_year,
                raw_json,
                expires_at,
            ],
        )?;
        Ok(())
    })
}
