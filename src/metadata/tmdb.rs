use serde::Deserialize;

use crate::error::CoreError;
use crate::models::{CreditPerson, MetadataDetail};

const TMDB_API_BASE: &str = "https://api.themoviedb.org/3";
const TMDB_POSTER_BASE: &str = "https://image.tmdb.org/t/p/w500";
const TMDB_BACKDROP_BASE: &str = "https://image.tmdb.org/t/p/w1280";
const TMDB_PROFILE_BASE: &str = "https://image.tmdb.org/t/p/w185";

#[derive(Debug, Deserialize)]
struct TmdbSearchResponse {
    results: Vec<TmdbSearchResult>,
}

#[derive(Debug, Deserialize)]
struct TmdbSearchResult {
    id: i64,
    title: Option<String>,
    name: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f64>,
    release_date: Option<String>,
    first_air_date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbDetailAppend {
    genres: Option<Vec<TmdbNamed>>,
    production_companies: Option<Vec<TmdbNamed>>,
    external_ids: Option<TmdbExternalIds>,
    credits: Option<TmdbCredits>,
    videos: Option<TmdbVideos>,
}

#[derive(Debug, Deserialize)]
struct TmdbNamed {
    name: String,
}

#[derive(Debug, Deserialize)]
struct TmdbExternalIds {
    imdb_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbCredits {
    cast: Option<Vec<TmdbCastMember>>,
    crew: Option<Vec<TmdbCrewMember>>,
}

#[derive(Debug, Deserialize)]
struct TmdbCastMember {
    name: String,
    character: Option<String>,
    profile_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbCrewMember {
    name: String,
    job: Option<String>,
    profile_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbVideos {
    results: Vec<TmdbVideoItem>,
}

#[derive(Debug, Deserialize)]
struct TmdbVideoItem {
    site: Option<String>,
    #[serde(rename = "type")]
    video_type: Option<String>,
    key: Option<String>,
}

/// Searches TMDB for a movie or series and enriches it with IMDb ID, backdrop, genres, credits, and trailer.
pub async fn fetch_tmdb_metadata(
    client: &reqwest::Client,
    api_key: &str,
    clean_title: &str,
    category: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    fetch_tmdb_metadata_with_base(
        client,
        TMDB_API_BASE,
        api_key,
        clean_title,
        category,
        cache_key,
    )
    .await
}

pub async fn fetch_tmdb_metadata_with_base(
    client: &reqwest::Client,
    api_base: &str,
    api_key: &str,
    clean_title: &str,
    category: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    let media_type =
        if category.eq_ignore_ascii_case("series") || category.eq_ignore_ascii_case("tv") {
            "tv"
        } else {
            "movie"
        };

    let base = api_base.trim_end_matches('/');
    let search_url = format!("{base}/search/{media_type}");
    let resp = client
        .get(&search_url)
        .query(&[("api_key", api_key), ("query", clean_title)])
        .send()
        .await?
        .error_for_status()?;

    let raw_json = resp.text().await?;
    let parsed: TmdbSearchResponse = serde_json::from_str(&raw_json)?;
    let first = parsed
        .results
        .into_iter()
        .next()
        .ok_or_else(|| CoreError::NotFound {
            msg: format!("No TMDB results found for '{clean_title}'"),
        })?;

    let mut external_id = Some(first.id.to_string());
    let mut genres = Vec::new();
    let mut studios = Vec::new();
    let mut credits = Vec::new();
    let mut trailer_youtube_id = None;

    // Fetch enriched details (external_ids, credits, videos, genres) in a single call
    let detail_url = format!("{base}/{media_type}/{}", first.id);
    if let Ok(det_resp) = client
        .get(&detail_url)
        .query(&[
            ("api_key", api_key),
            ("append_to_response", "external_ids,credits,videos"),
        ])
        .send()
        .await
    {
        if let Ok(det_ok) = det_resp.error_for_status() {
            if let Ok(det) = det_ok.json::<TmdbDetailAppend>().await {
                if let Some(imdb) = det
                    .external_ids
                    .and_then(|e| e.imdb_id)
                    .filter(|s| !s.is_empty())
                {
                    external_id = Some(imdb);
                }
                if let Some(gs) = det.genres {
                    genres = gs.into_iter().map(|g| g.name).collect();
                }
                if let Some(cs) = det.production_companies {
                    studios = cs.into_iter().take(5).map(|c| c.name).collect();
                }
                if let Some(cr) = det.credits {
                    if let Some(crew) = cr.crew {
                        for member in crew.into_iter().filter(|m| {
                            m.job
                                .as_deref()
                                .map(|j| j.eq_ignore_ascii_case("Director"))
                                .unwrap_or(false)
                        }) {
                            credits.push(CreditPerson {
                                role_type: "director".to_string(),
                                name: member.name,
                                character: Some("Director".to_string()),
                                avatar_url: member
                                    .profile_path
                                    .filter(|p| !p.is_empty())
                                    .map(|p| format!("{TMDB_PROFILE_BASE}{p}")),
                            });
                        }
                    }
                    if let Some(cast) = cr.cast {
                        for member in cast.into_iter().take(12) {
                            credits.push(CreditPerson {
                                role_type: "cast".to_string(),
                                name: member.name,
                                character: member.character.filter(|c| !c.is_empty()),
                                avatar_url: member
                                    .profile_path
                                    .filter(|p| !p.is_empty())
                                    .map(|p| format!("{TMDB_PROFILE_BASE}{p}")),
                            });
                        }
                    }
                }
                if let Some(vids) = det.videos {
                    trailer_youtube_id = vids
                        .results
                        .into_iter()
                        .find(|v| {
                            v.site
                                .as_deref()
                                .map(|s| s.eq_ignore_ascii_case("YouTube"))
                                .unwrap_or(false)
                                && v.video_type
                                    .as_deref()
                                    .map(|t| t.eq_ignore_ascii_case("Trailer"))
                                    .unwrap_or(false)
                        })
                        .and_then(|v| v.key);
                }
            }
        }
    }

    // Legacy fallback: check /{media_type}/{id}/external_ids if external_id is still numeric
    if external_id
        .as_deref()
        .map(|id| !id.starts_with("tt"))
        .unwrap_or(true)
    {
        let ext_url = format!("{base}/{media_type}/{}/external_ids", first.id);
        if let Ok(ext_resp) = client
            .get(&ext_url)
            .query(&[("api_key", api_key)])
            .send()
            .await
        {
            if let Ok(ext_ok) = ext_resp.error_for_status() {
                if let Ok(ext) = ext_ok.json::<TmdbExternalIds>().await {
                    if let Some(imdb) = ext.imdb_id.filter(|s| !s.is_empty()) {
                        external_id = Some(imdb);
                    }
                }
            }
        }
    }

    let date_str = first.release_date.or(first.first_air_date);
    let release_year = date_str
        .as_deref()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok());

    let poster_url = first
        .poster_path
        .filter(|p| !p.is_empty())
        .map(|p| format!("{TMDB_POSTER_BASE}{p}"));
    let backdrop_url = first
        .backdrop_path
        .filter(|p| !p.is_empty())
        .map(|p| format!("{TMDB_BACKDROP_BASE}{p}"));

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "tmdb".to_string(),
        external_id,
        clean_title: first
            .title
            .or(first.name)
            .unwrap_or_else(|| clean_title.to_string()),
        overview: first.overview.filter(|s| !s.is_empty()),
        poster_url,
        backdrop_url,
        rating: first.vote_average,
        release_year,
        genres,
        studios,
        trailer_youtube_id,
        credits,
    };

    Ok((detail, raw_json))
}
