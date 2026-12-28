use serde::Deserialize;

use crate::error::CoreError;
use crate::models::{ArtistAlbum, ArtistDetail, ArtistTopTrack};

const DEEZER_API_BASE: &str = "https://api.deezer.com";
const WIKI_SUMMARY_BASE: &str = "https://en.wikipedia.org/api/rest_v1/page/summary";

#[derive(Debug, Deserialize)]
struct DeezerArtistSearchResponse {
    data: Vec<DeezerArtist>,
}

#[derive(Debug, Deserialize)]
struct DeezerArtist {
    id: i64,
    name: String,
    picture_xl: Option<String>,
    picture_big: Option<String>,
    nb_fan: Option<i64>,
    nb_album: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct DeezerTopTracksResponse {
    data: Vec<DeezerTrack>,
}

#[derive(Debug, Deserialize)]
struct DeezerTrack {
    id: i64,
    title: String,
    duration: Option<i64>,
    preview: Option<String>,
    album: Option<DeezerTrackAlbum>,
}

#[derive(Debug, Deserialize)]
struct DeezerTrackAlbum {
    title: Option<String>,
    cover_big: Option<String>,
    cover_medium: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumsResponse {
    data: Vec<DeezerAlbum>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbum {
    id: i64,
    title: String,
    cover_big: Option<String>,
    cover_medium: Option<String>,
    release_date: Option<String>,
    record_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WikiSummary {
    extract: Option<String>,
}

/// Fetches rich musician/artist profile (HD picture, fans, Wikipedia bio, top tracks, and discography) with 0 API keys.
pub async fn get_artist_info(
    client: &reqwest::Client,
    artist_name: &str,
) -> Result<ArtistDetail, CoreError> {
    get_artist_info_with_bases(client, DEEZER_API_BASE, WIKI_SUMMARY_BASE, artist_name).await
}

pub async fn get_artist_info_with_bases(
    client: &reqwest::Client,
    deezer_base: &str,
    wiki_base: &str,
    artist_name: &str,
) -> Result<ArtistDetail, CoreError> {
    let base = deezer_base.trim_end_matches('/');
    let search_resp: DeezerArtistSearchResponse = client
        .get(format!("{base}/search/artist"))
        .query(&[("q", artist_name), ("limit", "1")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let artist = search_resp
        .data
        .into_iter()
        .next()
        .ok_or_else(|| CoreError::NotFound {
            msg: format!("Artist '{artist_name}' not found"),
        })?;

    let top_url = format!("{base}/artist/{}/top?limit=10", artist.id);
    let albums_url = format!("{base}/artist/{}/albums?limit=20", artist.id);
    let encoded_wiki_title: String =
        url::form_urlencoded::byte_serialize(artist.name.replace(' ', "_").as_bytes()).collect();
    let wiki_url = format!("{}/{encoded_wiki_title}", wiki_base.trim_end_matches('/'));

    let (top_res, alb_res, wiki_res) = futures_util::future::join3(
        client.get(&top_url).send(),
        client.get(&albums_url).send(),
        client.get(&wiki_url).send(),
    )
    .await;

    let mut top_tracks = Vec::new();
    if let Ok(resp) = top_res {
        if let Ok(ok_r) = resp.error_for_status() {
            if let Ok(parsed) = ok_r.json::<DeezerTopTracksResponse>().await {
                top_tracks = parsed
                    .data
                    .into_iter()
                    .map(|t| ArtistTopTrack {
                        track_id: t.id.to_string(),
                        title: t.title,
                        duration_secs: t.duration.unwrap_or(0),
                        preview_url: t.preview.filter(|p| !p.is_empty()),
                        album_title: t.album.as_ref().and_then(|a| a.title.clone()),
                        cover_url: t
                            .album
                            .and_then(|a| a.cover_big.or(a.cover_medium)),
                    })
                    .collect();
            }
        }
    }

    let mut albums = Vec::new();
    if let Ok(resp) = alb_res {
        if let Ok(ok_r) = resp.error_for_status() {
            if let Ok(parsed) = ok_r.json::<DeezerAlbumsResponse>().await {
                albums = parsed
                    .data
                    .into_iter()
                    .map(|a| ArtistAlbum {
                        album_id: a.id.to_string(),
                        title: a.title,
                        cover_url: a.cover_big.or(a.cover_medium),
                        release_date: a.release_date,
                        record_type: a.record_type,
                    })
                    .collect();
            }
        }
    }

    let mut bio = None;
    if let Ok(resp) = wiki_res {
        if let Ok(ok_r) = resp.error_for_status() {
            if let Ok(summary) = ok_r.json::<WikiSummary>().await {
                bio = summary.extract.filter(|s| !s.is_empty());
            }
        }
    }

    Ok(ArtistDetail {
        artist_id: artist.id.to_string(),
        name: artist.name,
        picture_url: artist.picture_xl.or(artist.picture_big),
        bio,
        fans_count: artist.nb_fan.unwrap_or(0),
        albums_count: artist.nb_album.unwrap_or(0),
        top_tracks,
        albums,
    })
}
