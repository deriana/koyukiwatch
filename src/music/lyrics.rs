use regex::Regex;
use serde::Deserialize;

use crate::error::CoreError;
use crate::models::{LyricLine, LyricsResult};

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

/// Parses an LRC timestamped lyrics string into sorted `(time_ms, text)` entries.
/// Supports `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss]`, and multiple timestamps per line.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let Ok(ts_re) = Regex::new(r"\[(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?\]") else {
        return Vec::new();
    };

    let mut lines = Vec::new();
    for raw_line in lrc.lines() {
        let mut timestamps = Vec::new();
        for caps in ts_re.captures_iter(raw_line) {
            let mins = caps
                .get(1)
                .and_then(|m| m.as_str().parse::<i64>().ok())
                .unwrap_or(0);
            let secs = caps
                .get(2)
                .and_then(|m| m.as_str().parse::<i64>().ok())
                .unwrap_or(0);
            let frac_ms = match caps.get(3).map(|m| m.as_str()) {
                Some(f) if f.len() == 1 => f.parse::<i64>().unwrap_or(0) * 100,
                Some(f) if f.len() == 2 => f.parse::<i64>().unwrap_or(0) * 10,
                Some(f) => f.parse::<i64>().unwrap_or(0),
                None => 0,
            };
            timestamps.push((mins * 60 + secs) * 1000 + frac_ms);
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = ts_re.replace_all(raw_line, "").trim().to_string();
        for time_ms in timestamps {
            lines.push(LyricLine {
                time_ms,
                text: text.clone(),
            });
        }
    }

    lines.sort_by_key(|l| l.time_ms);
    lines
}

/// Fetches synced (`.lrc` + parsed `synced_lines`) and plain lyrics from LRCLIB (free, zero API key).
pub async fn get_lyrics(
    client: &reqwest::Client,
    track_name: &str,
    artist_name: Option<&str>,
    duration_secs: Option<u32>,
) -> Result<LyricsResult, CoreError> {
    get_lyrics_with_urls(
        client,
        LRCLIB_GET_URL,
        LRCLIB_SEARCH_URL,
        track_name,
        artist_name,
        duration_secs,
    )
    .await
}

pub async fn get_lyrics_with_urls(
    client: &reqwest::Client,
    get_url: &str,
    search_url: &str,
    track_name: &str,
    artist_name: Option<&str>,
    duration_secs: Option<u32>,
) -> Result<LyricsResult, CoreError> {
    // 1. Exact lookup when artist_name is provided (with optional duration for tighter sync)
    if let Some(artist) = artist_name.filter(|a| !a.trim().is_empty()) {
        let mut params: Vec<(&str, String)> = vec![
            ("track_name", track_name.to_string()),
            ("artist_name", artist.to_string()),
        ];
        if let Some(dur) = duration_secs.filter(|&d| d > 0) {
            params.push(("duration", dur.to_string()));
        }
        if let Ok(resp) = client.get(get_url).query(&params).send().await {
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
    if records.is_empty() {
        return Err(CoreError::NotFound {
            msg: format!("No lyrics found for '{query}'"),
        });
    }

    // Pick best match: prioritize records with syncedLyrics, and closest duration if provided
    let best_idx = records
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let a_has_sync = a
                .synced_lyrics
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            let b_has_sync = b
                .synced_lyrics
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            b_has_sync.cmp(&a_has_sync).then_with(|| {
                if let Some(target_dur) = duration_secs {
                    let da = a
                        .duration
                        .map(|d| (d - f64::from(target_dur)).abs())
                        .unwrap_or(f64::MAX);
                    let db = b
                        .duration
                        .map(|d| (d - f64::from(target_dur)).abs())
                        .unwrap_or(f64::MAX);
                    da.total_cmp(&db)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
        })
        .map(|(i, _)| i)
        .unwrap_or(0);

    let best = records
        .into_iter()
        .nth(best_idx)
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
    let synced_lyrics = rec.synced_lyrics.filter(|s| !s.is_empty());
    let synced_lines = synced_lyrics
        .as_deref()
        .map(parse_lrc)
        .unwrap_or_default();

    LyricsResult {
        track_name: rec.track_name.unwrap_or_else(|| fallback_track.to_string()),
        artist_name: rec
            .artist_name
            .unwrap_or_else(|| fallback_artist.to_string()),
        album_name: rec.album_name.filter(|s| !s.is_empty()),
        duration_secs: rec.duration,
        instrumental: rec.instrumental.unwrap_or(false),
        plain_lyrics: rec.plain_lyrics.filter(|s| !s.is_empty()),
        synced_lyrics,
        synced_lines,
    }
}
