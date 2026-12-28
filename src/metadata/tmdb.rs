use serde::Deserialize;

use crate::error::CoreError;
use crate::models::MetadataDetail;

const TMDB_API_BASE: &str = "https://api.themoviedb.org/3";
const TMDB_IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w500";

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
    vote_average: Option<f64>,
    release_date: Option<String>,
    first_air_date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbExternalIds {
    imdb_id: Option<String>,
}

/// Searches TMDB for a movie or series and resolves its IMDb ID when available.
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
    let media_type = if category.eq_ignore_ascii_case("series") || category.eq_ignore_ascii_case("tv") {
        "tv"
    } else {
        "movie"
    };

    let search_url = format!("{}/search/{media_type}", api_base.trim_end_matches('/'));
    let resp = client
        .get(&search_url)
        .query(&[("api_key", api_key), ("query", clean_title)])
        .send()
        .await?
        .error_for_status()?;

    let raw_json = resp.text().await?;
    let parsed: TmdbSearchResponse = serde_json::from_str(&raw_json)?;
    let first = parsed.results.into_iter().next().ok_or_else(|| CoreError::NotFound {
        msg: format!("No TMDB results found for '{clean_title}'"),
    })?;

    let mut external_id = Some(first.id.to_string());
    let ext_url = format!(
        "{}/{media_type}/{}/external_ids",
        api_base.trim_end_matches('/'),
        first.id
    );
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

    let date_str = first.release_date.or(first.first_air_date);
    let release_year = date_str
        .as_deref()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok());

    let poster_url = first
        .poster_path
        .filter(|p| !p.is_empty())
        .map(|p| format!("{TMDB_IMAGE_BASE}{p}"));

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
        rating: first.vote_average,
        release_year,
    };

    Ok((detail, raw_json))
}
