use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::{CreditPerson, MetadataDetail};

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
    genres: Option<Vec<JikanNamed>>,
    studios: Option<Vec<JikanNamed>>,
    trailer: Option<JikanTrailer>,
}

#[derive(Debug, Deserialize)]
struct JikanNamed {
    name: String,
}

#[derive(Debug, Deserialize)]
struct JikanTrailer {
    youtube_id: Option<String>,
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

#[derive(Debug, Deserialize)]
struct JikanCharactersResponse {
    data: Vec<JikanCharacterEntry>,
}

#[derive(Debug, Deserialize)]
struct JikanCharacterEntry {
    character: JikanCharacterInfo,
    voice_actors: Option<Vec<JikanVoiceActor>>,
}

#[derive(Debug, Deserialize)]
struct JikanCharacterInfo {
    name: String,
    images: Option<JikanImages>,
}

#[derive(Debug, Deserialize)]
struct JikanVoiceActor {
    language: Option<String>,
    person: JikanPersonInfo,
}

#[derive(Debug, Deserialize)]
struct JikanPersonInfo {
    name: String,
    images: Option<JikanImages>,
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
    #[serde(rename = "bannerImage")]
    banner_image: Option<String>,
    genres: Option<Vec<String>>,
    studios: Option<AniListStudios>,
    trailer: Option<AniListTrailer>,
    characters: Option<AniListCharacters>,
}

#[derive(Debug, Deserialize)]
struct AniListTitle {
    romaji: Option<String>,
    english: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AniListCover {
    #[serde(rename = "extraLarge")]
    extra_large: Option<String>,
    large: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AniListStudios {
    nodes: Vec<AniListStudioNode>,
}

#[derive(Debug, Deserialize)]
struct AniListStudioNode {
    name: String,
}

#[derive(Debug, Deserialize)]
struct AniListTrailer {
    id: Option<String>,
    site: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AniListCharacters {
    edges: Vec<AniListCharacterEdge>,
}

#[derive(Debug, Deserialize)]
struct AniListCharacterEdge {
    node: Option<AniListCharNode>,
    #[serde(rename = "voiceActors")]
    voice_actors: Option<Vec<AniListVaNode>>,
}

#[derive(Debug, Deserialize)]
struct AniListCharNode {
    name: Option<AniListFullName>,
    image: Option<AniListImage>,
}

#[derive(Debug, Deserialize)]
struct AniListVaNode {
    name: Option<AniListFullName>,
    image: Option<AniListImage>,
}

#[derive(Debug, Deserialize)]
struct AniListFullName {
    full: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AniListImage {
    large: Option<String>,
}

/// Fetches anime metadata from Jikan API v4 (with characters/seiyuu), falling back to AniList GraphQL on HTTP 429.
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
    let base = jikan_base.trim_end_matches('/');
    let jikan_url = format!("{base}/anime");

    // Use a short 5s timeout for Jikan; on timeout, 429, 5xx, or empty result, fall back to AniList GraphQL.
    let jikan_resp = client
        .get(&jikan_url)
        .timeout(Duration::from_secs(5))
        .query(&[("q", clean_title), ("limit", "1")])
        .send()
        .await;

    let Ok(resp) = jikan_resp else {
        return fetch_anilist(client, anilist_url, clean_title, cache_key).await;
    };

    if !resp.status().is_success() {
        return fetch_anilist(client, anilist_url, clean_title, cache_key).await;
    }

    let raw_json = match resp.text().await {
        Ok(txt) => txt,
        Err(_) => return fetch_anilist(client, anilist_url, clean_title, cache_key).await,
    };

    let parsed: JikanSearchResponse = match serde_json::from_str(&raw_json) {
        Ok(p) => p,
        Err(_) => return fetch_anilist(client, anilist_url, clean_title, cache_key).await,
    };

    let Some(item) = parsed.data.into_iter().next() else {
        return fetch_anilist(client, anilist_url, clean_title, cache_key).await;
    };

    let poster_url = item
        .images
        .and_then(|imgs| imgs.jpg)
        .and_then(|jpg| jpg.large_image_url.or(jpg.image_url));

    let genres = item
        .genres
        .unwrap_or_default()
        .into_iter()
        .map(|g| g.name)
        .collect();
    let studios = item
        .studios
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.name)
        .collect();
    let trailer_youtube_id = item.trailer.and_then(|t| t.youtube_id);

    // Best-effort fetch of characters & Japanese voice actors (capped to 4s)
    let mut credits = Vec::new();
    let char_url = format!("{base}/anime/{}/characters", item.mal_id);
    if let Ok(ch_resp) = client
        .get(&char_url)
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if let Ok(ch_ok) = ch_resp.error_for_status() {
            if let Ok(ch_data) = ch_ok.json::<JikanCharactersResponse>().await {
                for entry in ch_data.data.into_iter().take(12) {
                    let jp_va = entry
                        .voice_actors
                        .unwrap_or_default()
                        .into_iter()
                        .find(|va| {
                            va.language
                                .as_deref()
                                .map(|l| l.eq_ignore_ascii_case("Japanese"))
                                .unwrap_or(false)
                        });
                    let (name, avatar_url) = if let Some(va) = jp_va {
                        let va_img = va
                            .person
                            .images
                            .and_then(|i| i.jpg)
                            .and_then(|j| j.image_url.or(j.large_image_url));
                        (va.person.name, va_img)
                    } else {
                        let ch_img = entry
                            .character
                            .images
                            .and_then(|i| i.jpg)
                            .and_then(|j| j.image_url.or(j.large_image_url));
                        (entry.character.name.clone(), ch_img)
                    };
                    credits.push(CreditPerson {
                        role_type: "character_va".to_string(),
                        name,
                        character: Some(entry.character.name),
                        avatar_url,
                    });
                }
            }
        }
    }

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "jikan".to_string(),
        external_id: Some(item.mal_id.to_string()),
        clean_title: item.title,
        overview: item.synopsis,
        poster_url,
        backdrop_url: None,
        rating: item.score,
        release_year: item.year,
        genres,
        studios,
        trailer_youtube_id,
        credits,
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
                coverImage { extraLarge large }
                bannerImage
                genres
                studios(isMain: true) { nodes { name } }
                trailer { id site }
                characters(sort: ROLE, perPage: 12) {
                    edges {
                        node { name { full } image { large } }
                        voiceActors(language: JAPANESE) { name { full } image { large } }
                    }
                }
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

    let poster_url = media
        .cover_image
        .and_then(|c| c.extra_large.or(c.large));
    let studios = media
        .studios
        .map(|s| s.nodes.into_iter().map(|n| n.name).collect())
        .unwrap_or_default();
    let trailer_youtube_id = media
        .trailer
        .filter(|t| {
            t.site
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("youtube"))
                .unwrap_or(false)
        })
        .and_then(|t| t.id);

    let mut credits = Vec::new();
    if let Some(chars) = media.characters {
        for edge in chars.edges {
            let char_name = edge.node.as_ref().and_then(|n| n.name.as_ref()).and_then(|n| n.full.clone());
            let char_img = edge.node.as_ref().and_then(|n| n.image.as_ref()).and_then(|i| i.large.clone());
            let va = edge.voice_actors.and_then(|mut v| v.drain(..).next());
            let (name, avatar_url) = if let Some(va_node) = va {
                let va_name = va_node
                    .name
                    .and_then(|n| n.full)
                    .or_else(|| char_name.clone())
                    .unwrap_or_default();
                let va_img = va_node.image.and_then(|i| i.large).or(char_img);
                (va_name, va_img)
            } else {
                (char_name.clone().unwrap_or_default(), char_img)
            };
            if !name.is_empty() {
                credits.push(CreditPerson {
                    role_type: "character_va".to_string(),
                    name,
                    character: char_name,
                    avatar_url,
                });
            }
        }
    }

    let detail = MetadataDetail {
        cache_key: cache_key.to_string(),
        provider: "anilist".to_string(),
        external_id: Some(media.id.to_string()),
        clean_title: title,
        overview: media.description,
        poster_url,
        backdrop_url: media.banner_image,
        rating: media.average_score.map(|s| f64::from(s) / 10.0),
        release_year: media.season_year,
        genres: media.genres.unwrap_or_default(),
        studios,
        trailer_youtube_id,
        credits,
    };

    Ok((detail, raw_json))
}
