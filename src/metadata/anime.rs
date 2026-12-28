use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::MetadataDetail;

const JIKAN_API_BASE: &str = "https://api.jikan.moe/v4";
const ANILIST_GRAPHQL_URL: &str = "https://graphql.anilist.co";

#[derive(Debug, Deserialize)]
struct JikanSearchResponse {
    data: Vec<JikanAnimeItem>,
}

#[derive(Debug, Deserialize)]
struct JikanAnimeItem {
    mal_id: i64,
    title: String,
    synopsis: Option<String>,
    score: Option<f64>,
    year: Option<i32>,
    images: Option<JikanImages>,
}

#[derive(Debug, Deserialize)]
struct JikanImages {
    jpg: Option<JikanImageUrls>,
}

#[derive(Debug, Deserialize)]
struct JikanImageUrls {
    large_image_url: Option<String>,
    image_url: Option<String>,
}

#[derive(Debug, Serialize)]
struct AniListRequest<'a> {
    query: &'a str,
    variables: AniListVariables<'a>,
}

#[derive(Debug, Serialize)]
struct AniListVariables<'a> {
    search: &'a str,
}

#[derive(Debug, Deserialize)]
struct AniListResponse {
    data: Option<AniListData>,
}

#[derive(Debug, Deserialize)]
struct AniListData {
    #[serde(rename = "Media")]
    media: Option<AniListMedia>,
}

#[derive(Debug, Deserialize)]
struct AniListMedia {
    id: i64,
    title: Option<AniListTitle>,
    description: Option<String>,
    #[serde(rename = "averageScore")]
    average_score: Option<i32>,
    #[serde(rename = "seasonYear")]
    season_year: Option<i32>,
    #[serde(rename = "coverImage")]
    cover_image: Option<AniListCover>,
}

#[derive(Debug, Deserialize)]
struct AniListTitle {
    romaji: Option<String>,
    english: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AniListCover {
    large: Option<String>,
}

/// Fetches anime metadata from Jikan API v4, falling back to AniList GraphQL on HTTP 429.
pub async fn fetch_anime_metadata(
    client: &reqwest::Client,
    clean_title: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    fetch_anime_metadata_with_urls(
        client,
        JIKAN_API_BASE,
        ANILIST_GRAPHQL_URL,
        clean_title,
        cache_key,
    )
    .await
}

pub async fn fetch_anime_metadata_with_urls(
    client: &reqwest::Client,
    jikan_base: &str,
    anilist_url: &str,
    clean_title: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    let jikan_url = format!("{}/anime", jikan_base.trim_end_matches('/'));
    let resp = client
        .get(&jikan_url)
        .query(&[("q", clean_title), ("limit", "1")])
        .send()
        .await?;

    if resp.status() == StatusCode::TOO_MANY_REQUESTS {
        return fetch_anilist(client, anilist_url, clean_title, cache_key).await;
    }

    let ok_resp = resp.error_for_status()?;
    let raw_json = ok_resp.text().await?;
    let parsed: JikanSearchResponse = serde_json::from_str(&raw_json)?;
    let item = parsed.data.into_iter().next().ok_or_else(|| CoreError::NotFound {
        msg: format!("No Jikan anime results found for '{clean_title}'"),
    })?;

    let poster_url = item
        .images
        .and_then(|imgs| imgs.jpg)
        .and_then(|jpg| jpg.large_image_url.or(jpg.image_url));

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "jikan".to_string(),
        external_id: Some(item.mal_id.to_string()),
        clean_title: item.title,
        overview: item.synopsis,
        poster_url,
        rating: item.score,
        release_year: item.year,
    };

    Ok((detail, raw_json))
}

async fn fetch_anilist(
    client: &reqwest::Client,
    anilist_url: &str,
    clean_title: &str,
    cache_key: &str,
) -> Result<(MetadataDetail, String), CoreError> {
    let query = r#"
        query ($search: String) {
            Media(search: $search, type: ANIME) {
                id
                title { romaji english }
                description(asHtml: false)
                averageScore
                seasonYear
                coverImage { large }
            }
        }
    "#;

    let req_body = AniListRequest {
        query,
        variables: AniListVariables {
            search: clean_title,
        },
    };

    let resp = client
        .post(anilist_url)
        .json(&req_body)
        .send()
        .await?
        .error_for_status()?;

    let raw_json = resp.text().await?;
    let parsed: AniListResponse = serde_json::from_str(&raw_json)?;
    let media = parsed
        .data
        .and_then(|d| d.media)
        .ok_or_else(|| CoreError::NotFound {
            msg: format!("No AniList results found for '{clean_title}'"),
        })?;

    let title = media
        .title
        .and_then(|t| t.english.or(t.romaji))
        .unwrap_or_else(|| clean_title.to_string());

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "anilist".to_string(),
        external_id: Some(media.id.to_string()),
        clean_title: title,
        overview: media.description,
        poster_url: media.cover_image.and_then(|c| c.large),
        rating: media.average_score.map(|s| f64::from(s) / 10.0),
        release_year: media.season_year,
    };

    Ok((detail, raw_json))
}
