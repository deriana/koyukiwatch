use regex::Regex;
use serde::Deserialize;

use crate::error::CoreError;
use crate::models::{CreditPerson, MetadataDetail};

const TVMAZE_SEARCH_URL: &str = "https://api.tvmaze.com/singlesearch/shows";
const IMDB_SUGGESTION_BASE: &str = "https://v3.sg.media-imdb.com/suggestion/x";

#[derive(Debug, Deserialize)]
struct TvMazeShow {
    id: i64,
    name: String,
    summary: Option<String>,
    genres: Option<Vec<String>>,
    premiered: Option<String>,
    rating: Option<TvMazeRating>,
    image: Option<TvMazeImage>,
    network: Option<TvMazeNetwork>,
    #[serde(rename = "webChannel")]
    web_channel: Option<TvMazeNetwork>,
    #[serde(rename = "_embedded")]
    embedded: Option<TvMazeEmbedded>,
}

#[derive(Debug, Deserialize)]
struct TvMazeRating {
    average: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct TvMazeImage {
    original: Option<String>,
    medium: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TvMazeNetwork {
    name: String,
}

#[derive(Debug, Deserialize)]
struct TvMazeEmbedded {
    cast: Option<Vec<TvMazeCastEntry>>,
}

#[derive(Debug, Deserialize)]
struct TvMazeCastEntry {
    person: TvMazePerson,
    character: Option<TvMazeCharacter>,
}

#[derive(Debug, Deserialize)]
struct TvMazePerson {
    name: String,
    image: Option<TvMazeImage>,
}

#[derive(Debug, Deserialize)]
struct TvMazeCharacter {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ImdbSuggestionResponse {
    d: Option<Vec<ImdbSuggestionItem>>,
}

#[derive(Debug, Deserialize)]
struct ImdbSuggestionItem {
    id: String,
    l: String,
    y: Option<i32>,
    s: Option<String>,
    i: Option<ImdbImage>,
}

#[derive(Debug, Deserialize)]
struct ImdbImage {
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
}

/// Fetches free no-API-key metadata for movies/series:
/// - `series`/`tv`: TVMaze (overview, rating, genres, poster, full cast + actor photos), falling back to IMDb CDN.
/// - `movie`: IMDb public suggestion CDN (IMDb ID, HD poster, release year, top cast).
pub async fn fetch_free_movie_or_series_metadata(
    client: &reqwest::Client,
    clean_title: &str,
    category: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    if category.eq_ignore_ascii_case("series") || category.eq_ignore_ascii_case("tv") {
        if let Ok(res) = fetch_tvmaze(client, TVMAZE_SEARCH_URL, clean_title, cache_key).await {
            return Ok(res);
        }
    }
    fetch_imdb_suggestion(client, IMDB_SUGGESTION_BASE, clean_title, cache_key).await
}

pub async fn fetch_tvmaze(
    client: &reqwest::Client,
    base_url: &str,
    clean_title: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    let resp = client
        .get(base_url)
        .query(&[("q", clean_title), ("embed", "cast")])
        .send()
        .await?
        .error_for_status()?;

    let raw_json = resp.text().await?;
    let show: TvMazeShow = serde_json::from_str(&raw_json)?;

    let overview = show
        .summary
        .map(|html| strip_html_tags(&html))
        .filter(|s| !s.is_empty());

    let release_year = show
        .premiered
        .as_deref()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok());

    let poster_url = show
        .image
        .as_ref()
        .and_then(|img| img.original.clone().or_else(|| img.medium.clone()));

    let mut studios = Vec::new();
    if let Some(net) = show.network.or(show.web_channel) {
        studios.push(net.name);
    }

    let mut credits = Vec::new();
    if let Some(cast) = show.embedded.and_then(|e| e.cast) {
        for entry in cast.into_iter().take(12) {
            credits.push(CreditPerson {
                role_type: "cast".to_string(),
                name: entry.person.name,
                character: entry.character.and_then(|c| c.name),
                avatar_url: entry
                    .person
                    .image
                    .and_then(|img| img.medium.or(img.original)),
            });
        }
    }

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "tvmaze".to_string(),
        external_id: Some(show.id.to_string()),
        clean_title: show.name,
        overview,
        poster_url,
        backdrop_url: None,
        rating: show.rating.and_then(|r| r.average),
        release_year,
        genres: show.genres.unwrap_or_default(),
        studios,
        trailer_youtube_id: None,
        credits,
    };

    Ok((detail, raw_json))
}

pub async fn fetch_imdb_suggestion(
    client: &reqwest::Client,
    base_url: &str,
    clean_title: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    let encoded: String = url::form_urlencoded::byte_serialize(clean_title.as_bytes()).collect();
    let url = format!("{}/{}.json", base_url.trim_end_matches('/'), encoded);

    let resp = client.get(&url).send().await?.error_for_status()?;
    let raw_json = resp.text().await?;
    let parsed: ImdbSuggestionResponse = serde_json::from_str(&raw_json)?;

    let item = parsed
        .d
        .unwrap_or_default()
        .into_iter()
        .find(|entry| entry.id.starts_with("tt"))
        .ok_or_else(|| CoreError::NotFound {
            msg: format!("No IMDb title found for '{clean_title}'"),
        })?;

    let credits = item
        .s
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|name| CreditPerson {
            role_type: "cast".to_string(),
            name: name.to_string(),
            character: None,
            avatar_url: None,
        })
        .collect();

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "imdb_public".to_string(),
        external_id: Some(item.id),
        clean_title: item.l,
        overview: None,
        poster_url: item.i.and_then(|img| img.image_url),
        backdrop_url: None,
        rating: None,
        release_year: item.y,
        genres: Vec::new(),
        studios: Vec::new(),
        trailer_youtube_id: None,
        credits,
    };

    Ok((detail, raw_json))
}

fn strip_html_tags(input: &str) -> String {
    let stripped = if let Ok(re) = Regex::new(r"<[^>]+>") {
        re.replace_all(input, " ").into_owned()
    } else {
        input.to_string()
    };
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}
