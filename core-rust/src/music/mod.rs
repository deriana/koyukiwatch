pub mod artist;
pub mod lyrics;
pub mod soundcloud;
pub mod ytmusic;

use std::collections::HashMap;

use crate::db::Database;
use crate::error::CoreError;
use crate::models::{
    ArtistDetail, LyricsResult, MusicHomeFeed, MusicHomeShelf, MusicStreamResult, MusicTrack,
};

/// Builds the Music Home feed combining YouTube Music home shelves and SoundCloud trending tracks.
pub async fn get_music_home(
    db: &Database,
    client: &reqwest::Client,
) -> Result<MusicHomeFeed, CoreError> {
    get_music_home_filtered(db, client, None).await
}

/// Builds the Music Home feed optionally filtered by `source` (`ytmusic` | `soundcloud` | `all`),
/// respecting `is_enabled` flags on `src_music_01` and `src_music_02`.
pub async fn get_music_home_filtered(
    db: &Database,
    client: &reqwest::Client,
    source: Option<&str>,
) -> Result<MusicHomeFeed, CoreError> {
    let mode = source.unwrap_or("all").trim().to_lowercase();
    let ytm_enabled = crate::config::get_source(db, "src_music_01")
        .map(|s| s.is_enabled)
        .unwrap_or(true);
    let sc_enabled = crate::config::get_source(db, "src_music_02")
        .map(|s| s.is_enabled)
        .unwrap_or(true);

    let want_ytm = match mode.as_str() {
        "ytmusic" | "youtube" | "src_music_01" => true,
        "soundcloud" | "src_music_02" => false,
        _ => ytm_enabled,
    };
    let want_sc = match mode.as_str() {
        "soundcloud" | "src_music_02" => true,
        "ytmusic" | "youtube" | "src_music_01" => false,
        _ => sc_enabled,
    };

    let ytm_fut = async {
        if want_ytm {
            ytmusic::get_home_shelves(client).await.unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let sc_top_fut = async {
        if want_sc {
            soundcloud::search_tracks(db, client, "top hits 2026", 12)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let sc_indo_fut = async {
        if want_sc {
            soundcloud::search_tracks(db, client, "lagu indonesia populer", 12)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    };

    let (ytm_shelves, sc_tracks, sc_indo_tracks) =
        futures_util::future::join3(ytm_fut, sc_top_fut, sc_indo_fut).await;

    let mut shelves = Vec::new();
    shelves.extend(ytm_shelves);

    if !sc_tracks.is_empty() {
        shelves.push(MusicHomeShelf {
            shelf_id: "sc_trending_tracks".to_string(),
            title: "SoundCloud Picks (Direct Audio)".to_string(),
            source: "soundcloud".to_string(),
            items: sc_tracks,
        });
    }
    if !sc_indo_tracks.is_empty() {
        shelves.push(MusicHomeShelf {
            shelf_id: "sc_indo_tracks".to_string(),
            title: "Populer Indonesia (SoundCloud)".to_string(),
            source: "soundcloud".to_string(),
            items: sc_indo_tracks,
        });
    }

    Ok(MusicHomeFeed { shelves })
}

/// Searches music across `ytmusic`, `soundcloud`, or `all` concurrently.
pub async fn search_music(
    db: &Database,
    client: &reqwest::Client,
    query: &str,
    source: Option<&str>,
    limit: u32,
) -> Result<Vec<MusicTrack>, CoreError> {
    let cap = (if limit == 0 { 10 } else { limit.min(30) }) as usize;
    let mode = source.unwrap_or("all").to_lowercase();

    match mode.as_str() {
        "ytmusic" | "youtube" | "src_music_01" => ytmusic::search_songs(client, query, cap).await,
        "soundcloud" | "src_music_02" => soundcloud::search_tracks(db, client, query, cap).await,
        _ => {
            let (ytm_res, sc_res) = futures_util::future::join(
                ytmusic::search_songs(client, query, cap),
                soundcloud::search_tracks(db, client, query, cap),
            )
            .await;
            let mut merged = Vec::new();
            if let Ok(ytm) = ytm_res {
                merged.extend(ytm);
            }
            if let Ok(sc) = sc_res {
                merged.extend(sc);
            }
            Ok(merged)
        }
    }
}

/// Resolves an audio stream for a music track:
/// - `soundcloud`: resolves transcoding URL directly to ad-free HLS `.m3u8` / progressive `.mp3`.
/// - `ytmusic`: returns embed URL AND automatically tries to match a direct ad-free SoundCloud audio stream when `title`/`artist` are supplied.
pub async fn get_music_stream(
    db: &Database,
    client: &reqwest::Client,
    source: &str,
    track_id: &str,
    stream_hint: Option<&str>,
    title: Option<&str>,
    artist: Option<&str>,
) -> Result<MusicStreamResult, CoreError> {
    if source.eq_ignore_ascii_case("soundcloud") || source == "src_music_02" {
        let hint = stream_hint
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| CoreError::Config {
                msg: "Missing 'stream_hint' (SoundCloud transcoding URL)".to_string(),
            })?;
        return soundcloud::resolve_transcoding_stream(db, client, track_id, hint).await;
    }

    // YouTube Music: embed URL + best-effort direct SoundCloud audio stream match for native players
    let embed_url = Some(format!("https://www.youtube.com/embed/{track_id}?autoplay=1"));
    let mut direct_url = None;
    let mut is_hls = false;

    if let Some(song_title) = title.filter(|s| !s.trim().is_empty()) {
        let q = match artist.filter(|a| !a.trim().is_empty()) {
            Some(a) => format!("{a} {song_title}"),
            None => song_title.to_string(),
        };
        if let Ok(sc_matches) = soundcloud::search_tracks(db, client, &q, 1).await {
            if let Some(first) = sc_matches.into_iter().next() {
                if let Some(sc_hint) = first.stream_hint {
                    if let Ok(sc_stream) = soundcloud::resolve_transcoding_stream(
                        db,
                        client,
                        &first.track_id,
                        &sc_hint,
                    )
                    .await
                    {
                        direct_url = sc_stream.stream_url;
                        is_hls = sc_stream.is_hls;
                    }
                }
            }
        }
    }

    Ok(MusicStreamResult {
        track_id: track_id.to_string(),
        source: "ytmusic".to_string(),
        stream_url: direct_url,
        is_hls,
        embed_url,
        headers: HashMap::new(),
    })
}

pub async fn get_lyrics(
    db: &Database,
    client: &reqwest::Client,
    track_name: &str,
    artist_name: Option<&str>,
    duration_secs: Option<u32>,
) -> Result<LyricsResult, CoreError> {
    // Offline-first lyrics cache lookup
    if let Ok(Some(cached)) =
        crate::library::storage::get_cached_lyrics(db, track_name, artist_name)
    {
        return Ok(cached);
    }

    let fetched = lyrics::get_lyrics(client, track_name, artist_name, duration_secs).await?;
    let _ = crate::library::storage::save_cached_lyrics(db, track_name, artist_name, &fetched);
    Ok(fetched)
}

pub async fn get_artist_info(
    client: &reqwest::Client,
    artist_name: &str,
) -> Result<ArtistDetail, CoreError> {
    artist::get_artist_info(client, artist_name).await
}
