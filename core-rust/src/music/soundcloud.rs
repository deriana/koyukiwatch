use std::collections::HashMap;

use regex::Regex;
use reqwest::StatusCode;
use serde::Deserialize;

use crate::config;
use crate::db::Database;
use crate::error::CoreError;
use crate::models::{MusicStreamResult, MusicTrack};

const SC_API_BASE: &str = "https://api-v2.soundcloud.com";
const SC_CLIENT_ID_KEY: &str = "soundcloud_client_id";

#[derive(Debug, Deserialize)]
struct ScSearchResponse {
    collection: Vec<ScTrack>,
}

#[derive(Debug, Deserialize)]
struct ScTrack {
    id: i64,
    title: Option<String>,
    duration: Option<i64>,
    artwork_url: Option<String>,
    permalink_url: Option<String>,
    playback_count: Option<i64>,
    genre: Option<String>,
    user: Option<ScUser>,
    media: Option<ScMedia>,
}

#[derive(Debug, Deserialize)]
struct ScUser {
    username: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScMedia {
    transcodings: Option<Vec<ScTranscoding>>,
}

#[derive(Debug, Deserialize)]
struct ScTranscoding {
    url: String,
    format: Option<ScFormat>,
}

#[derive(Debug, Deserialize)]
struct ScFormat {
    protocol: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScStreamUrlResponse {
    url: String,
}

/// Gets cached SoundCloud public `client_id` from SQLite or extracts a fresh one from SoundCloud JS assets.
pub async fn get_or_fetch_client_id(
    db: &Database,
    client: &reqwest::Client,
    force_refresh: bool,
) -> Result<String, CoreError> {
    if !force_refresh {
        if let Some(cid) = config::get_setting(db, SC_CLIENT_ID_KEY)?
            .filter(|s| s.len() >= 16)
        {
            return Ok(cid);
        }
    }

    let html = client
        .get("https://soundcloud.com/")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    let asset_re = Regex::new(r#"https://a-v2\.sndcdn\.com/assets/[^"']+\.js"#).map_err(|e| {
        CoreError::Parse {
            msg: e.to_string(),
        }
    })?;
    let cid_re = Regex::new(r#"client_id:"([A-Za-z0-9]{32})""#).map_err(|e| CoreError::Parse {
        msg: e.to_string(),
    })?;

    let js_urls: Vec<String> = asset_re
        .find_iter(&html)
        .map(|m| m.as_str().to_string())
        .collect();

    for js_url in js_urls.into_iter().rev().take(8) {
        if let Ok(resp) = client.get(&js_url).send().await {
            if let Ok(ok_resp) = resp.error_for_status() {
                if let Ok(js_text) = ok_resp.text().await {
                    if let Some(caps) = cid_re.captures(&js_text) {
                        if let Some(mat) = caps.get(1) {
                            let cid = mat.as_str().to_string();
                            let _ = config::set_setting(db, SC_CLIENT_ID_KEY, Some(cid.clone()));
                            return Ok(cid);
                        }
                    }
                }
            }
        }
    }

    Err(CoreError::Parse {
        msg: "Unable to extract SoundCloud public client_id".to_string(),
    })
}

/// Searches SoundCloud tracks via `api-v2.soundcloud.com/search/tracks`.
pub async fn search_tracks(
    db: &Database,
    client: &reqwest::Client,
    query: &str,
    limit: usize,
) -> Result<Vec<MusicTrack>, CoreError> {
    let mut cid = get_or_fetch_client_id(db, client, false).await?;
    let lim_str = limit.clamp(1, 30).to_string();

    let mut resp = client
        .get(format!("{SC_API_BASE}/search/tracks"))
        .query(&[
            ("q", query),
            ("client_id", cid.as_str()),
            ("limit", lim_str.as_str()),
        ])
        .send()
        .await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        cid = get_or_fetch_client_id(db, client, true).await?;
        resp = client
            .get(format!("{SC_API_BASE}/search/tracks"))
            .query(&[
                ("q", query),
                ("client_id", cid.as_str()),
                ("limit", lim_str.as_str()),
            ])
            .send()
            .await?;
    }

    let ok_resp = resp.error_for_status()?;
    let parsed: ScSearchResponse = ok_resp.json().await?;
    Ok(parsed
        .collection
        .into_iter()
        .filter_map(sc_track_to_model)
        .collect())
}

/// Resolves a SoundCloud transcoding URL into a direct playable HLS `.m3u8` or progressive `.mp3` URL.
pub async fn resolve_transcoding_stream(
    db: &Database,
    client: &reqwest::Client,
    track_id: &str,
    transcoding_url: &str,
) -> Result<MusicStreamResult, CoreError> {
    let mut cid = get_or_fetch_client_id(db, client, false).await?;

    let mut resp = client
        .get(transcoding_url)
        .query(&[("client_id", cid.as_str())])
        .send()
        .await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        cid = get_or_fetch_client_id(db, client, true).await?;
        resp = client
            .get(transcoding_url)
            .query(&[("client_id", cid.as_str())])
            .send()
            .await?;
    }

    let ok_resp = resp.error_for_status()?;
    let resolved: ScStreamUrlResponse = ok_resp.json().await?;
    let is_hls = resolved.url.contains(".m3u8") || transcoding_url.contains("/hls");

    Ok(MusicStreamResult {
        track_id: track_id.to_string(),
        source: "soundcloud".to_string(),
        stream_url: Some(resolved.url),
        is_hls,
        embed_url: None,
        headers: HashMap::new(),
    })
}

fn sc_track_to_model(t: ScTrack) -> Option<MusicTrack> {
    let title = t.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let artist = t
        .user
        .as_ref()
        .and_then(|u| u.username.clone())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let thumbnail_url = t
        .artwork_url
        .or_else(|| t.user.and_then(|u| u.avatar_url))
        .map(|u| u.replace("-large.", "-t500x500."));

    // Prefer progressive MP3 over HLS if available, otherwise take first transcoding (HLS AAC)
    let stream_hint = t.media.and_then(|m| m.transcodings).and_then(|list| {
        list.iter()
            .find(|tr| {
                tr.format
                    .as_ref()
                    .and_then(|f| f.protocol.as_deref())
                    .map(|p| p == "progressive")
                    .unwrap_or(false)
            })
            .or_else(|| list.first())
            .map(|tr| tr.url.clone())
    });

    let play_count = t.playback_count.map(|n| format!("{n} plays"));

    Some(MusicTrack {
        track_id: t.id.to_string(),
        source: "soundcloud".to_string(),
        title,
        artist,
        album: t.genre.filter(|g| !g.is_empty()),
        duration_ms: t.duration.unwrap_or(0),
        thumbnail_url,
        page_url: t
            .permalink_url
            .unwrap_or_else(|| format!("https://soundcloud.com/tracks/{}", t.id)),
        stream_hint,
        play_count,
    })
}
