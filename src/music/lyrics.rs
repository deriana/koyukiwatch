use serde::Deserialize;

use crate::error::CoreError;
use crate::models::LyricsResult;

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";

#[derive(Debug, Deserialize)]
struct LrcLibRecord {
    #[serde(rename = "trackName")]
    track_name: Option<String>,
    #[serde(rename = "artistName")]
    artist_name: Option<String>,
    #[serde(rename = "albumName")]
    album_name: Option<String>,
    duration: Option<f64>,
    instrumental: Option<bool>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
}

/// Fetches synced (`.lrc`) and plain lyrics from LRCLIB (free, zero API key).
pub async fn get_lyrics(
    client: &reqwest::Client,
    track_name: &str,
    artist_name: Option<&str>,
) -> Result<LyricsResult, CoreError> {
    get_lyrics_with_urls(
        client,
        LRCLIB_GET_URL,
        LRCLIB_SEARCH_URL,
        track_name,
        artist_name,
    )
    .await
}

pub async fn get_lyrics_with_urls(
    client: &reqwest::Client,
    get_url: &str,
    search_url: &str,
    track_name: &str,
    artist_name: Option<&str>,
) -> Result<LyricsResult, CoreError> {
    // 1. Exact lookup when artist_name is provided
    if let Some(artist) = artist_name.filter(|a| !a.trim().is_empty()) {
        if let Ok(resp) = client
            .get(get_url)
            .query(&[("track_name", track_name), ("artist_name", artist)])
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(rec) = resp.json::<LrcLibRecord>().await {
                    return Ok(to_lyrics_result(rec, track_name, artist));
                }
            }
        }
    }

    // 2. Fallback to fuzzy search
    let query = match artist_name.filter(|a| !a.trim().is_empty()) {
        Some(artist) => format!("{artist} {track_name}"),
        None => track_name.to_string(),
    };

    let resp = client
        .get(search_url)
        .query(&[("q", query.as_str())])
        .send()
        .await?
        .error_for_status()?;

    let records: Vec<LrcLibRecord> = resp.json().await?;
    // Prefer a match that includes synced LRC lyrics
    let best_idx = records
        .iter()
        .position(|r| r.synced_lyrics.as_deref().map(|s| !s.is_empty()).unwrap_or(false))
        .or(if records.is_empty() { None } else { Some(0) });
    let best = best_idx
        .and_then(|idx| records.into_iter().nth(idx))
        .ok_or_else(|| CoreError::NotFound {
            msg: format!("No lyrics found for '{query}'"),
        })?;

    Ok(to_lyrics_result(
        best,
        track_name,
        artist_name.unwrap_or("Unknown Artist"),
    ))
}

fn to_lyrics_result(rec: LrcLibRecord, fallback_track: &str, fallback_artist: &str) -> LyricsResult {
    LyricsResult {
        track_name: rec.track_name.unwrap_or_else(|| fallback_track.to_string()),
        artist_name: rec
            .artist_name
            .unwrap_or_else(|| fallback_artist.to_string()),
        album_name: rec.album_name.filter(|s| !s.is_empty()),
        duration_secs: rec.duration,
        instrumental: rec.instrumental.unwrap_or(false),
        plain_lyrics: rec.plain_lyrics.filter(|s| !s.is_empty()),
        synced_lyrics: rec.synced_lyrics.filter(|s| !s.is_empty()),
    }
}
