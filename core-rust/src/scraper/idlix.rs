use std::collections::{HashMap, HashSet};

use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

use crate::config;
use crate::db::Database;
use crate::error::CoreError;
use crate::models::{
    BatchQualityGroup, CollectionItem, CreditPerson, DownloadMirrorLink, EpisodeEntry,
    EpisodeStreamInfo, GenreItem, HomeCardItem, HomeRow, MediaDetailResponse, MediaItem,
    MetadataDetail, ScrapingSource,
};
use crate::scraper::fetch_html_with_redirect_check;
use crate::scraper::generic::{stable_media_id, GenericHtmlProvider};
use crate::scraper::MediaProvider;

/// Resolves a TMDB image path (e.g. `"/abc.jpg"` or full URL) into a full HTTPS URL.
pub fn tmdb_image_url(raw: Option<&str>, size: &str) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_string())
    } else if trimmed.starts_with('/') {
        Some(format!("https://image.tmdb.org/t/p/{size}{trimmed}"))
    } else {
        Some(format!("https://image.tmdb.org/t/p/{size}/{trimmed}"))
    }
}

/// Performs a JSON GET against an IDLIX `/api/...` route and auto-updates `base_url` on host redirect.
async fn fetch_idlix_json(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    api_path: &str,
) -> Result<(Value, String), CoreError> {
    let base = config::validate_http_url(&source.base_url)?;
    let target = base.join(api_path)?;
    let resp = client
        .get(target)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await?
        .error_for_status()?;

    let final_url = resp.url().clone();
    let final_origin = final_url.origin().ascii_serialization();
    let orig_origin = base.origin().ascii_serialization();
    if final_origin != "null" && final_origin != orig_origin {
        let auto_save = config::get_setting(db, "auto_save_redirect")?
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(true);
        if auto_save {
            let _ = config::update_source_url(db, &source.source_id, &final_origin);
        }
    }

    let origin = if final_origin != "null" {
        final_origin
    } else {
        source.base_url.trim_end_matches('/').to_string()
    };
    let val: Value = resp.json().await?;
    Ok((val, origin))
}

/// Parses a single JSON movie/series entry from IDLIX `/api/homepage`, `/api/movies`, `/api/series`, or `/api/search`.
fn parse_api_card(entry: &Value, base_origin: &str, source_id: &str) -> Option<HomeCardItem> {
    // Handle `latest_episodes` rows (`{ episodeNumber, season: { seasonNumber }, series: { title, slug, posterPath } }`)
    if let Some(series_obj) = entry.get("series").filter(|v| v.is_object()) {
        let slug = series_obj.get("slug").and_then(Value::as_str)?.trim();
        let title = series_obj.get("title").and_then(Value::as_str)?.trim();
        if slug.is_empty() || title.is_empty() {
            return None;
        }
        let s_num = entry
            .get("season")
            .and_then(|s| s.get("seasonNumber"))
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let e_num = entry
            .get("episodeNumber")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let page_url = format!("{}/series/{slug}", base_origin.trim_end_matches('/'));
        let poster = tmdb_image_url(
            series_obj
                .get("posterPath")
                .and_then(Value::as_str)
                .or_else(|| entry.get("stillPath").and_then(Value::as_str)),
            "w500",
        );
        return Some(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: "series".to_string(),
            raw_title: title.to_string(),
            page_url,
            thumbnail_url: poster,
            badge: Some(format!("S{s_num} E{e_num}")),
            subtitle_meta: entry
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string()),
        });
    }

    // Handle `featured` wrapper (`{ contentType, content: { ... } }`) or direct item object
    let outer_type = entry.get("contentType").and_then(Value::as_str);
    let obj = entry
        .get("content")
        .filter(|v| v.is_object())
        .unwrap_or(entry);

    let slug = obj.get("slug").and_then(Value::as_str)?.trim();
    let title = obj
        .get("title")
        .or_else(|| obj.get("name"))
        .and_then(Value::as_str)?
        .trim();
    if slug.is_empty() || title.is_empty() {
        return None;
    }

    let content_type = obj
        .get("contentType")
        .and_then(Value::as_str)
        .or(outer_type)
        .unwrap_or_default();
    let is_series = content_type.eq_ignore_ascii_case("tv_series")
        || content_type.eq_ignore_ascii_case("series")
        || (obj.get("firstAirDate").is_some() && obj.get("releaseDate").is_none())
        || obj.get("numberOfSeasons").is_some();

    let category = if is_series { "series" } else { "movie" };
    let path_prefix = if is_series { "series" } else { "movie" };
    let page_url = format!("{}/{path_prefix}/{slug}", base_origin.trim_end_matches('/'));

    let thumbnail_url = tmdb_image_url(
        obj.get("posterPath")
            .and_then(Value::as_str)
            .or_else(|| obj.get("backdropPath").and_then(Value::as_str)),
        "w500",
    );

    let quality = obj
        .get("quality")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let badge = quality.or_else(|| {
        Some(if is_series { "Series" } else { "HD" }.to_string())
    });

    let year = obj
        .get("releaseDate")
        .or_else(|| obj.get("firstAirDate"))
        .and_then(Value::as_str)
        .and_then(|d| d.get(0..4))
        .filter(|y| y.chars().all(|c| c.is_ascii_digit()));

    let rating = parse_f64_field(obj.get("voteAverage"))
        .filter(|&r| r > 0.0)
        .map(|r| format!("★ {r:.1}"));

    let subtitle_meta = match (rating, year) {
        (Some(r), Some(y)) => Some(format!("{r} • {y}")),
        (Some(r), None) => Some(r),
        (None, Some(y)) => Some(y.to_string()),
        (None, None) => None,
    };

    Some(HomeCardItem {
        media_id: stable_media_id(source_id, &page_url),
        source_id: source_id.to_string(),
        category: category.to_string(),
        raw_title: title.to_string(),
        page_url,
        thumbnail_url,
        badge,
        subtitle_meta,
    })
}

/// Parses `/api/homepage` JSON into `HomeRow`s with HD TMDB posters.
pub fn parse_api_homepage(json: &Value, base_origin: &str, source_id: &str) -> Vec<HomeRow> {
    let mut rows = Vec::new();
    let mut idx = 0usize;

    for section_key in ["above", "below"] {
        let Some(modules) = json.get(section_key).and_then(Value::as_array) else {
            continue;
        };
        for module in modules {
            let mod_type = module
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let raw_title = module
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            let title = if !raw_title.is_empty() {
                raw_title.to_string()
            } else if mod_type == "tmdb_trending" {
                "Trending Minggu Ini".to_string()
            } else {
                continue;
            };

            let Some(data_arr) = module.get("data").and_then(Value::as_array) else {
                continue;
            };
            let mut seen = HashSet::new();
            let mut items = Vec::new();
            for entry in data_arr {
                if let Some(card) = parse_api_card(entry, base_origin, source_id) {
                    if seen.insert(card.page_url.clone()) {
                        items.push(card);
                    }
                }
            }
            if items.is_empty() {
                continue;
            }

            let slug: String = title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let more = if mod_type.contains("series") || mod_type.contains("episode") {
                "/api/v1/film/series?source_id=src_film_01"
            } else {
                "/api/v1/film/movies?source_id=src_film_01"
            };
            rows.push(HomeRow {
                row_id: format!("idlix_{idx}_{slug}"),
                title: format!("{title} (IDLIX)"),
                kind: "remote_carousel".to_string(),
                source_id: Some(source_id.to_string()),
                more_endpoint: Some(more.to_string()),
                items,
            });
            idx += 1;
        }
    }

    rows
}

/// Fetches IDLIX homepage rows via `/api/homepage` JSON with SSR HTML fallback.
pub async fn fetch_home_rows(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
) -> Result<Vec<HomeRow>, CoreError> {
    if let Ok((json, origin)) = fetch_idlix_json(db, client, source, "/api/homepage").await {
        let rows = parse_api_homepage(&json, &origin, &source.source_id);
        if !rows.is_empty() {
            return Ok(rows);
        }
    }
    let (html, final_url) =
        fetch_html_with_redirect_check(db, client, source, &source.base_url).await?;
    Ok(parse_home_rows(&html, &final_url, &source.source_id))
}

/// Fetches paginated IDLIX movies or series catalog via `/api/movies` or `/api/series` with SSR fallback.
pub async fn fetch_catalog(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    is_series: bool,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let page_num = page.max(1);
    let api_path = if is_series {
        format!("/api/series?page={page_num}")
    } else {
        format!("/api/movies?page={page_num}")
    };

    if let Ok((json, origin)) = fetch_idlix_json(db, client, source, &api_path).await {
        let total_pages = json
            .get("totalPages")
            .and_then(Value::as_u64)
            .unwrap_or(1) as u32;
        if page_num > total_pages {
            return Ok(Vec::new());
        }
        if let Some(arr) = json.get("data").and_then(Value::as_array) {
            let items: Vec<HomeCardItem> = arr
                .iter()
                .filter_map(|v| parse_api_card(v, &origin, &source.source_id))
                .collect();
            return Ok(items);
        }
    }

    if page_num > 1 {
        return Ok(Vec::new());
    }
    let base = source.base_url.trim_end_matches('/');
    let target = format!("{base}{}", if is_series { "/series" } else { "/movie" });
    let (html, final_url) = fetch_html_with_redirect_check(db, client, source, &target).await?;
    Ok(parse_sr_only_list(&html, &final_url, &source.source_id))
}

/// Fetches IDLIX genres via `/api/genres` with `/genre` SSR fallback.
pub async fn fetch_genres(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
) -> Result<Vec<GenreItem>, CoreError> {
    if let Ok((json, origin)) = fetch_idlix_json(db, client, source, "/api/genres").await {
        if let Some(arr) = json.get("data").and_then(Value::as_array) {
            let mut items = Vec::new();
            let mut seen = HashSet::new();
            for g in arr {
                let slug = g
                    .get("slug")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim();
                let name = g
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim();
                if !slug.is_empty() && !name.is_empty() && seen.insert(slug.to_string()) {
                    items.push(GenreItem {
                        slug: slug.to_string(),
                        name: name.to_string(),
                        source_id: source.source_id.clone(),
                        category: "movie".to_string(),
                        url: format!("{}/genre/{slug}", origin.trim_end_matches('/')),
                    });
                }
            }
            if !items.is_empty() {
                return Ok(items);
            }
        }
    }

    let url = format!("{}/genre", source.base_url.trim_end_matches('/'));
    let (html, final_url) = fetch_html_with_redirect_check(db, client, source, &url).await?;
    Ok(parse_genre_list(&html, &final_url, &source.source_id))
}

/// Fetches paginated IDLIX items for a genre slug combining `/api/movies?genre=...` and `/api/series?genre=...`.
pub async fn fetch_by_genre(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    slug: &str,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let page_num = page.max(1);
    let encoded_slug: String = url::form_urlencoded::byte_serialize(slug.as_bytes()).collect();
    let mv_path = format!("/api/movies?genre={encoded_slug}&page={page_num}");
    let sr_path = format!("/api/series?genre={encoded_slug}&page={page_num}");

    let (mv_res, sr_res) = futures_util::future::join(
        fetch_idlix_json(db, client, source, &mv_path),
        fetch_idlix_json(db, client, source, &sr_path),
    )
    .await;

    if mv_res.is_ok() || sr_res.is_ok() {
        let mut mv_cards = Vec::new();
        let mut sr_cards = Vec::new();
        if let Ok((json, origin)) = mv_res {
            let total = json.get("totalPages").and_then(Value::as_u64).unwrap_or(1) as u32;
            if page_num <= total {
                if let Some(arr) = json.get("data").and_then(Value::as_array) {
                    mv_cards.extend(
                        arr.iter()
                            .filter_map(|v| parse_api_card(v, &origin, &source.source_id)),
                    );
                }
            }
        }
        if let Ok((json, origin)) = sr_res {
            let total = json.get("totalPages").and_then(Value::as_u64).unwrap_or(1) as u32;
            if page_num <= total {
                if let Some(arr) = json.get("data").and_then(Value::as_array) {
                    sr_cards.extend(
                        arr.iter()
                            .filter_map(|v| parse_api_card(v, &origin, &source.source_id)),
                    );
                }
            }
        }

        let mut merged = Vec::with_capacity(mv_cards.len() + sr_cards.len());
        let mut seen = HashSet::new();
        let mut mv_iter = mv_cards.into_iter();
        let mut sr_iter = sr_cards.into_iter();
        loop {
            let mut progressed = false;
            if let Some(m) = mv_iter.next() {
                progressed = true;
                if seen.insert(m.page_url.clone()) {
                    merged.push(m);
                }
            }
            if let Some(s) = sr_iter.next() {
                progressed = true;
                if seen.insert(s.page_url.clone()) {
                    merged.push(s);
                }
            }
            if !progressed {
                break;
            }
        }
        return Ok(merged);
    }

    if page_num > 1 {
        return Ok(Vec::new());
    }
    let target = format!("{}/genre/{slug}", source.base_url.trim_end_matches('/'));
    let (html, final_url) = fetch_html_with_redirect_check(db, client, source, &target).await?;
    Ok(parse_sr_only_list(&html, &final_url, &source.source_id))
}

/// Searches IDLIX via `/api/search?q=...` when configured with `/search`, falling back to `GenericHtmlProvider`
/// when `search_path_template` is overridden (e.g. custom HTML mock servers in tests).
pub async fn search_items(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    query: &str,
    page: u32,
    user_agent: &str,
) -> Result<Vec<MediaItem>, CoreError> {
    if !source.is_enabled {
        return Err(CoreError::Config {
            msg: format!("Scraping source '{}' is disabled", source.source_id),
        });
    }
    if source.base_url.trim().is_empty() {
        return Err(CoreError::Config {
            msg: format!("Scraping source '{}' has empty base_url", source.source_id),
        });
    }

    let uses_idlix_search = source.search_path_template.starts_with("/search")
        || source.search_path_template.starts_with("/api/search");

    if uses_idlix_search {
        if page > 1 {
            return Ok(Vec::new());
        }
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        let api_path = format!("/api/search?q={encoded}");
        if let Ok((json, origin)) = fetch_idlix_json(db, client, source, &api_path).await {
            if let Some(arr) = json.get("results").and_then(Value::as_array) {
                let items = arr
                    .iter()
                    .filter_map(|v| parse_api_card(v, &origin, &source.source_id))
                    .map(|c| MediaItem {
                        media_id: c.media_id,
                        source_id: c.source_id,
                        raw_title: c.raw_title,
                        page_url: c.page_url,
                        thumbnail_url: c.thumbnail_url,
                        category: c.category,
                    })
                    .collect();
                return Ok(items);
            }
        }
    }

    let provider = GenericHtmlProvider::new(user_agent);
    provider.search(db, client, source, query, page).await
}

/// Fetches full IDLIX movie or TV series detail (including TMDB metadata, cast, and all season episodes)
/// via `/api/movies/{slug}` or `/api/series/{slug}`, falling back to SSR HTML `parse_detail`.
pub async fn fetch_detail(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    page_url: &str,
) -> Result<MediaDetailResponse, CoreError> {
    if let Some((is_series, slug)) = extract_kind_and_slug(page_url) {
        let api_path = if is_series {
            format!("/api/series/{slug}")
        } else {
            format!("/api/movies/{slug}")
        };

        if let Ok((json, origin)) = fetch_idlix_json(db, client, source, &api_path).await {
            let mut detail = parse_api_detail(&json, page_url, &origin, &source.source_id, is_series);

            if is_series {
                let season_nums: Vec<i64> = json
                    .get("seasons")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        let mut nums: Vec<i64> = arr
                            .iter()
                            .filter(|s| {
                                s.get("isPublished")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(true)
                            })
                            .filter_map(|s| s.get("seasonNumber").and_then(Value::as_i64))
                            .filter(|&n| n > 0)
                            .collect();
                        nums.sort_unstable();
                        nums.dedup();
                        nums
                    })
                    .unwrap_or_default();

                let futs = season_nums.iter().map(|&s_num| {
                    let path = format!("/api/series/{slug}/season/{s_num}");
                    async move { (s_num, fetch_idlix_json(db, client, source, &path).await) }
                });
                let season_results = futures_util::future::join_all(futs).await;
                let base_clean = origin.trim_end_matches('/');

                for (s_num, res) in season_results {
                    let Ok((s_json, _)) = res else {
                        continue;
                    };
                    let Some(ep_arr) = s_json
                        .get("season")
                        .and_then(|s| s.get("episodes"))
                        .and_then(Value::as_array)
                    else {
                        continue;
                    };
                    for ep in ep_arr {
                        if !ep
                            .get("isPublished")
                            .and_then(Value::as_bool)
                            .unwrap_or(true)
                        {
                            continue;
                        }
                        let ep_num = ep
                            .get("episodeNumber")
                            .and_then(Value::as_i64)
                            .unwrap_or(1);
                        let ep_name = ep
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty());
                        let title = match ep_name {
                            Some(n) if season_nums.len() > 1 => {
                                format!("Season {s_num} Episode {ep_num} - {n}")
                            }
                            Some(n) => format!("Episode {ep_num} - {n}"),
                            None if season_nums.len() > 1 => {
                                format!("Season {s_num} Episode {ep_num}")
                            }
                            None => format!("Episode {ep_num}"),
                        };
                        let ep_url =
                            format!("{base_clean}/series/{slug}?season={s_num}&episode={ep_num}&play=1");
                        let released_at = ep
                            .get("airDate")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToString::to_string);
                        detail.episodes.push(EpisodeEntry {
                            episode_id: format!("s{s_num}e{ep_num}"),
                            title,
                            page_url: ep_url,
                            released_at,
                        });
                    }
                }
            }

            return Ok(detail);
        }
    }

    let (html, final_url) = fetch_html_with_redirect_check(db, client, source, page_url).await?;
    Ok(parse_detail(&html, &final_url, &source.source_id))
}

fn parse_api_detail(
    json: &Value,
    page_url: &str,
    _origin: &str,
    source_id: &str,
    is_series: bool,
) -> MediaDetailResponse {
    let raw_title = json
        .get("title")
        .or_else(|| json.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled")
        .to_string();

    let poster_url = tmdb_image_url(json.get("posterPath").and_then(Value::as_str), "w780");
    let backdrop_url = tmdb_image_url(json.get("backdropPath").and_then(Value::as_str), "w1280")
        .or_else(|| {
            json.get("backdrops")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .and_then(|p| tmdb_image_url(Some(p), "w1280"))
        });

    let synopsis = json
        .get("overview")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let mut scraped_info = HashMap::new();
    let release_str = json
        .get("releaseDate")
        .or_else(|| json.get("firstAirDate"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(d) = release_str {
        scraped_info.insert("Released".to_string(), d.to_string());
    }
    let release_year = release_str
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<i32>().ok());

    if let Some(q) = json
        .get("quality")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        scraped_info.insert("Quality".to_string(), q.to_string());
    }
    if let Some(mins) = json.get("runtime").and_then(Value::as_i64).filter(|&m| m > 0) {
        scraped_info.insert("Duration".to_string(), format!("{mins} menit"));
    }
    if let Some(c) = json
        .get("country")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        scraped_info.insert("Country".to_string(), c.to_string());
    }

    let genres: Vec<String> = json
        .get("genres")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|g| {
                    g.as_str()
                        .or_else(|| g.get("name").and_then(Value::as_str))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    if !genres.is_empty() {
        scraped_info.insert("Genre".to_string(), genres.join(", "));
    }

    let studios: Vec<String> = json
        .get("productionCompanies")
        .or_else(|| json.get("networks"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    s.as_str()
                        .or_else(|| s.get("name").and_then(Value::as_str))
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(ToString::to_string)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut credits = Vec::new();
    if let Some(dir) = json
        .get("director")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        scraped_info.insert("Director".to_string(), dir.to_string());
        credits.push(CreditPerson {
            role_type: "director".to_string(),
            name: dir.to_string(),
            character: Some("Director".to_string()),
            avatar_url: tmdb_image_url(
                json.get("directorProfilePath").and_then(Value::as_str),
                "w185",
            ),
        });
    }

    if let Some(cast_arr) = json.get("cast").and_then(Value::as_array) {
        for c in cast_arr.iter().take(20) {
            let Some(name) = c
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let character = c
                .get("character")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let avatar_url =
                tmdb_image_url(c.get("profilePath").and_then(Value::as_str), "w185");
            credits.push(CreditPerson {
                role_type: "cast".to_string(),
                name: name.to_string(),
                character,
                avatar_url,
            });
        }
    }

    let rating = parse_f64_field(json.get("voteAverage")).filter(|&r| r > 0.0);
    let trailer_youtube_id = json
        .get("trailerUrl")
        .and_then(Value::as_str)
        .and_then(extract_youtube_id);

    let category = if is_series { "series" } else { "movie" };
    let clean_title = json
        .get("originalTitle")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.is_ascii())
        .unwrap_or(&raw_title)
        .to_string();

    let metadata = Some(MetadataDetail {
        cache_key: format!("{category}:{}", raw_title.to_lowercase()),
        provider: "idlix_tmdb".to_string(),
        external_id: json
            .get("imdbId")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        clean_title,
        overview: synopsis.clone(),
        poster_url: poster_url.clone(),
        backdrop_url,
        rating,
        release_year,
        genres,
        studios,
        trailer_youtube_id,
        credits,
    });

    MediaDetailResponse {
        media_id: stable_media_id(source_id, page_url),
        source_id: source_id.to_string(),
        category: category.to_string(),
        raw_title,
        page_url: page_url.to_string(),
        poster_url,
        synopsis,
        scraped_info,
        metadata,
        episodes: Vec::new(),
        batch_packages: Vec::new(),
    }
}

/// Builds honest watch info for IDLIX pages: IDLIX enforces `X-Frame-Options: DENY` and Cloudflare Turnstile
/// on its video session API, so we return the direct browser play URL without attempting any anti-bot bypass.
pub fn build_watch_stream_info(title: &str, page_url: &str) -> EpisodeStreamInfo {
    let play_url = if let Ok(mut parsed) = Url::parse(page_url.trim()) {
        let has_play = parsed.query_pairs().any(|(k, _)| k == "play");
        if !has_play {
            parsed.query_pairs_mut().append_pair("play", "1");
        }
        parsed.to_string()
    } else if page_url.contains('?') {
        format!("{page_url}&play=1")
    } else {
        format!("{page_url}?play=1")
    };

    EpisodeStreamInfo {
        title: title.to_string(),
        default_embed_url: None,
        direct_streams: Vec::new(),
        mirrors: Vec::new(),
        download_groups: vec![BatchQualityGroup {
            quality: "Player Resmi IDLIX (Browser)".to_string(),
            links: vec![DownloadMirrorLink {
                host: "Buka di IDLIX".to_string(),
                url: play_url,
            }],
        }],
    }
}

fn extract_kind_and_slug(page_url: &str) -> Option<(bool, String)> {
    let parsed = Url::parse(page_url.trim()).ok()?;
    let mut segs = parsed.path_segments()?;
    let first = segs.next()?;
    let slug = segs.next()?.trim();
    if slug.is_empty() {
        return None;
    }
    match first {
        "movie" => Some((false, slug.to_string())),
        "series" => Some((true, slug.to_string())),
        _ => None,
    }
}

fn parse_f64_field(v: Option<&Value>) -> Option<f64> {
    let val = v?;
    val.as_f64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn extract_youtube_id(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    let host = parsed.host_str().unwrap_or_default().to_lowercase();
    if host.contains("youtu.be") {
        return parsed
            .path_segments()?
            .next()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
    }
    if host.contains("youtube.com") {
        for (k, v) in parsed.query_pairs() {
            if k == "v" && !v.is_empty() {
                return Some(v.into_owned());
            }
        }
        let segs: Vec<_> = parsed.path_segments()?.collect();
        if segs.len() >= 2 && (segs[0] == "embed" || segs[0] == "shorts") && !segs[1].is_empty() {
            return Some(segs[1].to_string());
        }
    }
    None
}

/// Parses IDLIX home rows from its SSR SEO catalog (`section.sr-only[aria-label='IDLIX content catalog']`).
pub fn parse_home_rows(html: &str, base_url: &str, source_id: &str) -> Vec<HomeRow> {
    let document = Html::parse_document(html);
    let (Ok(group_sel), Ok(h2_sel), Ok(li_sel), Ok(a_sel)) = (
        Selector::parse("section.sr-only[aria-label='IDLIX content catalog'] > div"),
        Selector::parse("h2"),
        Selector::parse("ul > li"),
        Selector::parse("a[href]"),
    ) else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    for (idx, group) in document.select(&group_sel).enumerate() {
        let title = group
            .select(&h2_sel)
            .next()
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let mut items = Vec::new();
        for li in group.select(&li_sel) {
            let Some(a) = li.select(&a_sel).next() else {
                continue;
            };
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let raw_title = clean_text(a);
            if raw_title.is_empty() {
                continue;
            }
            let page_url = resolve_url(base_url, href);
            let category = if href.starts_with("/series/") {
                "series"
            } else {
                "movie"
            };
            items.push(HomeCardItem {
                media_id: stable_media_id(source_id, &page_url),
                source_id: source_id.to_string(),
                category: category.to_string(),
                raw_title,
                page_url,
                thumbnail_url: None,
                badge: Some(if category == "series" { "Series" } else { "Movie" }.to_string()),
                subtitle_meta: None,
            });
        }

        if !items.is_empty() {
            let slug = title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>();
            rows.push(HomeRow {
                row_id: format!("idlix_{idx}_{slug}"),
                title,
                kind: "remote_carousel".to_string(),
                source_id: Some(source_id.to_string()),
                more_endpoint: Some("/api/v1/film/movies?source_id=src_film_01".to_string()),
                items,
            });
        }
    }
    rows
}

/// Parses IDLIX SSR `section.sr-only ul > li` listings (`/movie`, `/series`, `/genre/{slug}`).
pub fn parse_sr_only_list(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let (Ok(li_sel), Ok(a_sel), Ok(span_sel)) = (
        Selector::parse("section.sr-only ul > li"),
        Selector::parse("a[href]"),
        Selector::parse("span"),
    ) else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for li in document.select(&li_sel) {
        let Some(a) = li.select(&a_sel).next() else {
            continue;
        };
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        if !href.starts_with("/movie/") && !href.starts_with("/series/") {
            continue;
        }
        let page_url = resolve_url(base_url, href);
        if !seen.insert(page_url.clone()) {
            continue;
        }
        let raw_title = clean_text(a);
        if raw_title.is_empty() {
            continue;
        }
        let year_meta = li
            .select(&span_sel)
            .next()
            .map(clean_text)
            .map(|s| s.trim_matches(|c| c == '(' || c == ')' || c == ' ').to_string())
            .filter(|s| !s.is_empty());
        let category = if href.starts_with("/series/") {
            "series"
        } else {
            "movie"
        };

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: category.to_string(),
            raw_title,
            page_url,
            thumbnail_url: None,
            badge: Some(if category == "series" { "Series" } else { "Movie" }.to_string()),
            subtitle_meta: year_meta,
        });
    }
    items
}

/// Parses `/genre` (`section.sr-only nav ul li a[href^='/genre/']`).
pub fn parse_genre_list(html: &str, base_url: &str, source_id: &str) -> Vec<GenreItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("section.sr-only nav ul li a[href^='/genre/']") else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for a in document.select(&a_sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let url = resolve_url(base_url, href);
        let slug = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string();
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let raw_name = clean_text(a);
        let name = raw_name
            .strip_prefix("Film & Serial ")
            .unwrap_or(&raw_name)
            .trim()
            .to_string();
        items.push(GenreItem {
            slug,
            name,
            source_id: source_id.to_string(),
            category: "movie".to_string(),
            url,
        });
    }
    items
}

/// Parses `/collection` JSON-LD `CollectionPage.mainEntity.itemListElement`.
pub fn parse_collections(html: &str, base_url: &str) -> Vec<CollectionItem> {
    let document = Html::parse_document(html);
    let Ok(ld_sel) = Selector::parse("script[type='application/ld+json']") else {
        return Vec::new();
    };

    let mut collections = Vec::new();
    for script in document.select(&ld_sel) {
        let raw = script.text().collect::<Vec<_>>().join("");
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        extract_collection_items(&val, base_url, &mut collections);
    }
    collections
}

fn extract_collection_items(
    val: &serde_json::Value,
    base_url: &str,
    out: &mut Vec<CollectionItem>,
) {
    if let Some(arr) = val.as_array() {
        for item in arr {
            extract_collection_items(item, base_url, out);
        }
        return;
    }
    if val.get("@type").and_then(|v| v.as_str()) == Some("CollectionPage") {
        if let Some(elements) = val
            .get("mainEntity")
            .and_then(|m| m.get("itemListElement"))
            .and_then(|e| e.as_array())
        {
            for el in elements {
                let name = el
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim();
                let url = el
                    .get("url")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim();
                if !name.is_empty() && !url.is_empty() {
                    out.push(CollectionItem {
                        name: name.to_string(),
                        url: resolve_url(base_url, url),
                    });
                }
            }
        }
    }
}

/// Parses an IDLIX movie/series detail page from JSON-LD and `article.sr-only`.
pub fn parse_detail(html: &str, page_url: &str, source_id: &str) -> MediaDetailResponse {
    let document = Html::parse_document(html);

    let mut raw_title = Selector::parse("article.sr-only h1")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .unwrap_or_default();
    let mut poster_url = None;
    let mut synopsis = None;
    let mut scraped_info = HashMap::new();

    if let Ok(ld_sel) = Selector::parse("script[type='application/ld+json']") {
        for script in document.select(&ld_sel) {
            let raw = script.text().collect::<Vec<_>>().join("");
            let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let candidates: Vec<&serde_json::Value> = if let Some(arr) = val.as_array() {
                arr.iter().collect()
            } else {
                vec![&val]
            };
            for item in candidates {
                let typ = item.get("@type").and_then(|v| v.as_str()).unwrap_or_default();
                if typ == "Movie" || typ == "TVSeries" {
                    if raw_title.is_empty() {
                        if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                            raw_title = n.to_string();
                        }
                    }
                    if let Some(d) = item.get("description").and_then(|v| v.as_str()) {
                        synopsis = Some(d.to_string());
                    }
                    if let Some(img) = item
                        .get("image")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                    {
                        poster_url = Some(img.to_string());
                    }
                    if let Some(date) = item.get("datePublished").and_then(|v| v.as_str()) {
                        scraped_info.insert("Released".to_string(), date.to_string());
                    }
                    if let Some(dur) = item.get("duration").and_then(|v| v.as_str()) {
                        scraped_info.insert("Duration".to_string(), dur.to_string());
                    }
                    if let Some(dir) = item
                        .get("director")
                        .and_then(|d| d.get("name"))
                        .and_then(|v| v.as_str())
                    {
                        scraped_info.insert("Director".to_string(), dir.to_string());
                    }
                }
            }
        }
    }

    if raw_title.is_empty() {
        raw_title = "Untitled".to_string();
    }

    let category = if page_url.contains("/series/") {
        "series"
    } else {
        "movie"
    };

    MediaDetailResponse {
        media_id: stable_media_id(source_id, page_url),
        source_id: source_id.to_string(),
        category: category.to_string(),
        raw_title,
        page_url: page_url.to_string(),
        poster_url,
        synopsis,
        scraped_info,
        metadata: None,
        episodes: Vec::new(),
        batch_packages: Vec::new(),
    }
}

fn clean_text(el: scraper::ElementRef<'_>) -> String {
    el.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn resolve_url(base: &str, relative: &str) -> String {
    if let Ok(b) = Url::parse(base) {
        if let Ok(j) = b.join(relative.trim()) {
            return j.to_string();
        }
    }
    relative.trim().to_string()
}
