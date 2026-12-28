use serde_json::{json, Value};

use crate::error::CoreError;
use crate::models::{MusicHomeShelf, MusicTrack};

const YTM_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const YTM_BROWSE_URL: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const YTM_SONGS_FILTER: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";

fn ytm_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20250101.01.00",
            "hl": "en",
            "gl": "ID"
        }
    })
}

/// Searches songs on YouTube Music via the public InnerTube `WEB_REMIX` endpoint.
pub async fn search_songs(
    client: &reqwest::Client,
    query: &str,
    limit: usize,
) -> Result<Vec<MusicTrack>, CoreError> {
    let payload = json!({
        "context": ytm_context(),
        "query": query,
        "params": YTM_SONGS_FILTER
    });

    let resp = client
        .post(YTM_SEARCH_URL)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&payload)
        .send()
        .await?
        .error_for_status()?;

    let val: Value = resp.json().await?;
    let mut renderers = Vec::new();
    collect_by_key(&val, "musicResponsiveListItemRenderer", &mut renderers, limit.max(1) * 2);

    let mut tracks = Vec::new();
    for item in renderers {
        if let Some(track) = parse_responsive_item(item) {
            tracks.push(track);
            if tracks.len() >= limit {
                break;
            }
        }
    }
    Ok(tracks)
}

/// Fetches YouTube Music home shelves (`FEmusic_home`).
pub async fn get_home_shelves(client: &reqwest::Client) -> Result<Vec<MusicHomeShelf>, CoreError> {
    let payload = json!({
        "context": ytm_context(),
        "browseId": "FEmusic_home"
    });

    let resp = client
        .post(YTM_BROWSE_URL)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&payload)
        .send()
        .await?
        .error_for_status()?;

    let val: Value = resp.json().await?;
    let mut shelf_nodes = Vec::new();
    collect_by_key(&val, "musicCarouselShelfRenderer", &mut shelf_nodes, 8);

    let mut shelves = Vec::new();
    for (idx, shelf) in shelf_nodes.into_iter().enumerate() {
        let title = shelf
            .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title/runs")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                    .collect::<String>()
            })
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp_item) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(track) = parse_responsive_item(resp_item) {
                        items.push(track);
                    }
                } else if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(track) = parse_two_row_item(two_row) {
                        items.push(track);
                    }
                }
            }
        }

        if !items.is_empty() {
            let slug: String = title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            shelves.push(MusicHomeShelf {
                shelf_id: format!("ytm_{idx}_{slug}"),
                title,
                source: "ytmusic".to_string(),
                items,
            });
        }
    }

    Ok(shelves)
}

fn parse_responsive_item(item: &Value) -> Option<MusicTrack> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(|v| v.as_str())?;

    let cols = item.get("flexColumns")?.as_array()?;
    let title = col_runs(cols.first()?)
        .into_iter()
        .map(|(t, _)| t)
        .collect::<String>()
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }

    let mut artist = String::new();
    let mut album = None;
    let mut duration_ms = 0i64;
    if let Some(col1) = cols.get(1) {
        let parts: Vec<String> = col_runs(col1)
            .into_iter()
            .map(|(t, _)| t.trim().to_string())
            .filter(|s| !s.is_empty() && s != "•" && s != "Song" && s != "Video")
            .collect();
        for (idx, part) in parts.iter().enumerate() {
            if let Some(ms) = parse_mm_ss(part) {
                duration_ms = ms;
            } else if idx == 0 || artist.is_empty() {
                artist = part.clone();
            } else if album.is_none() && !part.ends_with("plays") && !part.ends_with("views") {
                album = Some(part.clone());
            }
        }
    }

    let play_count = cols.get(2).and_then(|c| {
        let joined = col_runs(c)
            .into_iter()
            .map(|(t, _)| t)
            .collect::<String>()
            .trim()
            .to_string();
        if joined.is_empty() {
            None
        } else {
            Some(joined)
        }
    });

    let thumbnail_url = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(upgrade_ytm_thumbnail);

    Some(MusicTrack {
        track_id: video_id.to_string(),
        source: "ytmusic".to_string(),
        title,
        artist: if artist.is_empty() {
            "Unknown Artist".to_string()
        } else {
            artist
        },
        album,
        duration_ms,
        thumbnail_url,
        page_url: format!("https://music.youtube.com/watch?v={video_id}"),
        stream_hint: Some(video_id.to_string()),
        play_count,
    })
}

fn parse_two_row_item(item: &Value) -> Option<MusicTrack> {
    let title = item
        .pointer("/title/runs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
        })
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let video_id = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(|v| v.as_str());
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str());

    let (track_id, page_url, stream_hint) = if let Some(vid) = video_id {
        (
            vid.to_string(),
            format!("https://music.youtube.com/watch?v={vid}"),
            Some(vid.to_string()),
        )
    } else {
        let bid = browse_id?;
        (
            bid.to_string(),
            format!("https://music.youtube.com/browse/{bid}"),
            None,
        )
    };

    let subtitle = item
        .pointer("/subtitle/runs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
        })
        .unwrap_or_default();

    let thumbnail_url = item
        .pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(upgrade_ytm_thumbnail);

    Some(MusicTrack {
        track_id,
        source: "ytmusic".to_string(),
        title,
        artist: if subtitle.trim().is_empty() {
            "YouTube Music".to_string()
        } else {
            subtitle.trim().to_string()
        },
        album: None,
        duration_ms: 0,
        thumbnail_url,
        page_url,
        stream_hint,
        play_count: None,
    })
}

fn col_runs(col: &Value) -> Vec<(String, Option<String>)> {
    col.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let text = r.get("text")?.as_str()?.to_string();
                    let browse = r
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(|b| b.as_str())
                        .map(|s| s.to_string());
                    Some((text, browse))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_mm_ss(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    match parts.as_slice() {
        [m, s] => {
            let mins = m.parse::<i64>().ok()?;
            let secs = s.parse::<i64>().ok()?;
            Some((mins * 60 + secs) * 1000)
        }
        [h, m, s] => {
            let hrs = h.parse::<i64>().ok()?;
            let mins = m.parse::<i64>().ok()?;
            let secs = s.parse::<i64>().ok()?;
            Some((hrs * 3600 + mins * 60 + secs) * 1000)
        }
        _ => None,
    }
}

fn upgrade_ytm_thumbnail(url: &str) -> String {
    url.replace("=w120-h120-", "=w544-h544-")
        .replace("=w60-h60-", "=w544-h544-")
}

fn collect_by_key<'a>(val: &'a Value, target: &str, out: &mut Vec<&'a Value>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(found) = map.get(target) {
                out.push(found);
                if out.len() >= limit {
                    return;
                }
            }
            for v in map.values() {
                collect_by_key(v, target, out, limit);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_by_key(v, target, out, limit);
            }
        }
        _ => {}
    }
}
